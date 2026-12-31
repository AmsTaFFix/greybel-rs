use greybel_core::syntax::greybel::{TypeBody, TypeMember};
use greybel_core::{Ast, NodeKind, Span};

use super::Inference;
use super::custom::{MemberNameTable, TypeSource};
use super::declarations::TypeAlias;
use crate::annotation::{
    AliasDoc, CommentTable, FunctionDoc, ParamDoc, PropertyDoc, TextPosition, TypeDoc, TypeExpr,
};
use crate::model::{DocumentIndex, TypeDefinition, TypeDefinitionBody, TypeNameId, TypeNameKind};
use crate::types::TypeId;

impl Inference<'_> {
    /// Also registers aliases.
    pub(super) fn collect_type_statements(&mut self, document: usize) -> Vec<TypeSource> {
        let ast = self.program.documents[document].ast;
        let comments = self.program.documents[document].comments;
        let index = DocumentIndex::try_from(document).expect("value fits the target integer type");
        let mut sources = Vec::new();
        let comment_aliases: Vec<(Span, AliasDoc)> = self.program.documents[document]
            .comments
            .blocks
            .iter()
            .flat_map(|block| {
                block
                    .doc
                    .aliases
                    .iter()
                    .map(|alias| (block.spans[alias.line], alias.clone()))
            })
            .collect();

        for (span, alias) in comment_aliases {
            let id = self.insert_type_name(index, alias.name, TypeNameKind::Alias, span);

            self.declarations.insert_alias(
                id,
                TypeAlias {
                    parameters: alias.type_parameters,
                    ty: alias.ty,
                },
            );
        }

        for &node in ast.type_syntax.declarations() {
            let NodeKind::TypeStatement(statement) = ast.kind(node) else {
                continue;
            };
            let name = ast.slice(statement.name).to_owned();
            let parameters = statement
                .type_parameters
                .iter()
                .map(|&parameter| ast.slice(parameter).to_owned())
                .collect();
            let (description, examples) = Self::read_doc(ast, comments, ast.span(node));

            match &statement.body {
                TypeBody::Alias(ty) => {
                    if let Some(ty) = TypeExpr::parse(ast.slice(*ty)) {
                        self.model.add_type_definition(TypeDefinition {
                            name: name.clone(),
                            document: index,
                            description,
                            examples,
                            body: TypeDefinitionBody::Alias(ty.clone()),
                        });

                        let id =
                            self.insert_type_name(index, name, TypeNameKind::Alias, statement.name);

                        self.declarations
                            .insert_alias(id, TypeAlias { parameters, ty });
                    }
                }
                TypeBody::Members { base, members } => {
                    let (mut doc, names) =
                        Self::type_doc(ast, comments, name, parameters, *base, members);

                    doc.description = description;
                    self.model.add_type_definition(TypeDefinition {
                        name: doc.name.clone(),
                        document: index,
                        description: doc.description.clone(),
                        examples,
                        body: TypeDefinitionBody::Members(doc.clone()),
                    });
                    sources.push(TypeSource {
                        span: ast.span(node),
                        name_span: statement.name,
                        doc,
                        names,
                    });
                }
            }
        }

        sources
    }

    fn read_doc(ast: &Ast, comments: &CommentTable, span: Span) -> (Option<String>, Vec<String>) {
        comments
            .doc_at(ast.lines().line(span.start))
            .map(|doc| (doc.description.clone(), doc.examples.clone()))
            .unwrap_or_default()
    }

    fn type_doc(
        ast: &Ast,
        comments: &CommentTable,
        name: String,
        type_parameters: Vec<String>,
        extends: Option<Span>,
        members: &[TypeMember],
    ) -> (TypeDoc, MemberNameTable) {
        let parse = |span: Option<Span>| span.and_then(|span| TypeExpr::parse(ast.slice(span)));
        let mut doc = TypeDoc {
            name,
            line: 0,
            virtual_type: true,
            type_parameters,
            extends: parse(extends),
            properties: Vec::new(),
            functions: Vec::new(),
            description: None,
        };
        let mut names = MemberNameTable::default();

        for member in members {
            let member_name = ast.slice(member.name).to_owned();
            let (description, examples) = Self::read_doc(ast, comments, member.name);

            match &member.parameters {
                Some(parameters) => {
                    names.functions.push(member.name);
                    doc.functions.push(FunctionDoc {
                        line: 0,
                        name: member_name,
                        name_position: TextPosition::default(),
                        params: parameters
                            .iter()
                            .map(|parameter| ParamDoc {
                                name: ast.slice(parameter.name).to_owned(),
                                name_position: TextPosition::default(),
                                ty: parse(parameter.ty),
                                description: None,
                                optional: parameter.optional,
                            })
                            .collect(),
                        returns: parse(member.ty),
                        mutated_parameter: None,
                        description,
                        examples,
                    });
                }
                None => {
                    if let Some(ty) = parse(member.ty) {
                        names.properties.push(vec![member.name]);
                        doc.properties.push(PropertyDoc {
                            line: 0,
                            path: vec![member_name],
                            path_positions: vec![TextPosition::default()],
                            ty,
                            description,
                            optional: member.optional,
                            readonly: member.readonly,
                        });
                    }
                }
            }
        }

        (doc, names)
    }

    pub(super) fn alias_type(&mut self, id: TypeNameId, arguments: &[TypeId]) -> TypeId {
        let Some(alias) = self.declarations.alias(id).cloned() else {
            return TypeId::UNKNOWN;
        };

        if self.declarations.is_in_alias(id) {
            return TypeId::UNKNOWN;
        }

        let depth = self.position.type_parameters.len();

        for (index, parameter) in alias.parameters.iter().enumerate() {
            let argument = arguments.get(index).copied().unwrap_or(TypeId::ANY);

            self.position
                .type_parameters
                .push((parameter.clone(), argument));
        }

        self.declarations.enter_alias(id);

        let document = self.model.type_scope().get(id).document;
        let previous = (self.position.document, self.position.scope);

        self.position.document = document;
        self.position.scope = self.program.top_level_scope(document);

        let ty = self.resolve_type(&alias.ty);

        (self.position.document, self.position.scope) = previous;
        self.declarations.exit_alias();
        self.position.type_parameters.truncate(depth);

        ty
    }
}
