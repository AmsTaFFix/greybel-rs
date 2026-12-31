use std::sync::Arc;

use greybel_core::{NodeId, NodeKind, Span};
use greybel_symbols::annotations::{ANY, BOOL, BOOLEAN, NEVER, NIL, TAG_PREFIX, Tag, UNKNOWN};
use greybel_symbols::names::SELF;
use greybel_symbols::types;

use super::Inference;
use crate::annotation::{DocComment, ParamDoc, TemplateDoc, TextPosition, TypeExpr, TypeLiteral};
use crate::diagnostic::DiagnosticKind;
use crate::model::{DeclaredParameter, DocumentIndex, KeyRef, MapId, MapOrigin, TypeReach};
use crate::types::{FunctionRef, LiteralType, Type, TypeId};

impl Inference<'_> {
    pub(crate) fn doc_at(&self, node: NodeId) -> Option<&Arc<DocComment>> {
        let ast = self.ast();
        let line = ast.lines().line(ast.span(node).start);

        self.program
            .document(self.position.document)
            .comments
            .doc_at(line)
    }

    pub(crate) fn written_type_expr(&mut self, span: Span) -> Option<TypeExpr> {
        let text = self.ast().slice(span);
        let expr = TypeExpr::parse(text);

        if expr.is_none() {
            self.report_span(
                self.position.document,
                DiagnosticKind::InvalidAnnotation,
                span,
                format!("Cannot parse the type \"{text}\"."),
            );
        }

        expr
    }

    pub(crate) fn with_written_types(
        &mut self,
        function: NodeId,
        comment: Option<Arc<DocComment>>,
    ) -> Option<Arc<DocComment>> {
        let ast = self.ast();
        let NodeKind::Function(declaration) = ast.kind(function) else {
            return comment;
        };
        let types = &ast.type_syntax;
        let parameters: Vec<(String, Span)> = ast
            .list(declaration.parameters)
            .iter()
            .filter_map(|&parameter| {
                let variable = match ast.kind(parameter) {
                    NodeKind::Assignment(assignment) => assignment.variable,
                    _ => parameter,
                };
                let span = types.parameter(variable)?;

                Some((ast.text(variable)?.to_owned(), span))
            })
            .collect();
        let returns = types.return_type(function);
        let templates: Vec<String> = types
            .templates(function)
            .iter()
            .map(|&name| ast.slice(name).to_owned())
            .collect();

        if parameters.is_empty() && returns.is_none() && templates.is_empty() {
            return comment;
        }

        let mut doc = comment.as_deref().cloned().unwrap_or_default();

        for (name, span) in parameters {
            let Some(ty) = TypeExpr::parse(ast.slice(span)) else {
                continue;
            };

            match doc.params.iter_mut().find(|param| param.name == name) {
                Some(param) => param.ty = Some(ty),
                None => doc.params.push(ParamDoc {
                    name,
                    name_position: TextPosition::default(),
                    ty: Some(ty),
                    description: None,
                    optional: false,
                }),
            }
        }

        if let Some(ty) = returns.and_then(|span| TypeExpr::parse(ast.slice(span))) {
            doc.returns = Some(ty);
        }

        for name in templates {
            if !doc.templates.iter().any(|template| template.name == name) {
                doc.templates.push(TemplateDoc { name, bound: None });
            }
        }

        Some(Arc::new(doc))
    }

    pub(crate) fn validate_written_types(&mut self, function: NodeId) {
        if self.position.context.current.is_some() {
            return;
        }

        let ast = self.ast();
        let NodeKind::Function(declaration) = ast.kind(function) else {
            return;
        };
        let types = &ast.type_syntax;
        let comment = declaration
            .assignment
            .and_then(|assignment| self.doc_at(assignment))
            .map(Arc::clone);

        for &parameter in ast.list(declaration.parameters) {
            let variable = match ast.kind(parameter) {
                NodeKind::Assignment(assignment) => assignment.variable,
                _ => parameter,
            };
            let Some(span) = types.parameter(variable) else {
                continue;
            };
            let name = ast.text(variable).unwrap_or_default();

            self.written_type_expr(span);

            let has_doc_type = comment.as_ref().is_some_and(|doc| {
                doc.params
                    .iter()
                    .any(|param| param.name == name && param.ty.is_some())
            });

            if has_doc_type {
                self.report_span(
                    self.position.document,
                    DiagnosticKind::InvalidAnnotation,
                    span,
                    format!(
                        "\"{name}\" has a type in code and in {TAG_PREFIX}{}.",
                        Tag::Param
                    ),
                );
            }
        }

        if let Some(span) = types.return_type(function) {
            self.written_type_expr(span);

            if comment.as_ref().is_some_and(|doc| doc.returns.is_some()) {
                self.report_span(
                    self.position.document,
                    DiagnosticKind::InvalidAnnotation,
                    span,
                    format!(
                        "The return type is in code and in {TAG_PREFIX}{}.",
                        Tag::Returns
                    ),
                );
            }
        }
    }

    pub(crate) fn annotated_type_at(&mut self, node: NodeId) -> Option<TypeId> {
        let ast = self.ast();

        if let NodeKind::Assignment(assignment) = ast.kind(node)
            && let Some(span) = ast.type_syntax.variable(assignment.variable)
        {
            let expr = self.written_type_expr(span)?;
            let ty = self.resolve_type(&expr);

            return (ty != TypeId::UNKNOWN).then_some(ty);
        }

        let ty = match self.doc_at(node)?.defined_type.clone() {
            Some(define) => self.resolve_type(&define),
            None => self.custom_type_at(node)?,
        };

        (ty != TypeId::UNKNOWN).then_some(ty)
    }

    pub(crate) fn resolve_type(&mut self, expr: &TypeExpr) -> TypeId {
        match expr {
            TypeExpr::Union(variants) => {
                let variants: Vec<TypeId> = variants
                    .iter()
                    .map(|variant| self.resolve_type(variant))
                    .collect();

                self.types.union_all(variants)
            }
            TypeExpr::Literal(TypeLiteral::String(text)) => self
                .types
                .insert(Type::Literal(LiteralType::String(text.as_str().into()))),
            TypeExpr::Literal(TypeLiteral::Number(text)) => {
                let value = text.parse().unwrap_or_default();

                self.types
                    .insert(Type::Literal(LiteralType::from_number(value)))
            }
            TypeExpr::Tuple(elements) => {
                let elements: Vec<TypeId> = elements
                    .iter()
                    .map(|element| self.resolve_type(element))
                    .collect();
                let item = self.types.union_all(elements);

                self.types.list(item)
            }
            TypeExpr::Guard { .. } => TypeId::NUMBER,
            TypeExpr::Function {
                parameters,
                returns,
            } => {
                let parameters: Vec<DeclaredParameter> = parameters
                    .iter()
                    .enumerate()
                    .map(|(index, parameter)| DeclaredParameter {
                        name: parameter
                            .name
                            .clone()
                            .unwrap_or_else(|| format!("arg{}", index + 1)),
                        ty: self.resolve_type(&parameter.ty),
                        optional: parameter.optional,
                        description: None,
                    })
                    .collect();
                let return_type = match returns {
                    Some(returns) => self.resolve_type(returns),
                    None => TypeId::ANY,
                };
                let signature = self.model.insert_signature(parameters, return_type);

                self.types.function(FunctionRef::Signature(signature))
            }
            TypeExpr::Name { name, arguments } => {
                let arguments: Vec<TypeId> = arguments
                    .iter()
                    .map(|argument| self.resolve_type(argument))
                    .collect();
                let argument = |index: usize| arguments.get(index).copied().unwrap_or(TypeId::ANY);

                match name.as_str() {
                    types::NUMBER | BOOL | BOOLEAN => TypeId::NUMBER,
                    types::STRING => TypeId::STRING,
                    types::NULL | NIL => TypeId::NULL,
                    ANY => TypeId::ANY,
                    NEVER => TypeId::NEVER,
                    UNKNOWN => TypeId::UNKNOWN,
                    SELF => self.types.type_parameter(SELF),
                    types::FUNCTION | types::FUNC_REF => self.types.function(FunctionRef::Any),
                    types::LIST => self.types.list(argument(0)),
                    types::MAP => self.types.map(argument(0), argument(1)),
                    _ => self.resolve_type_name(name, arguments),
                }
            }
        }
    }

    fn resolve_type_name(&mut self, name: &str, arguments: Vec<TypeId>) -> TypeId {
        if let Some(ty) = self.known_type_name(name, arguments) {
            return ty;
        }

        if self.position.implicit_generics {
            return self.types.insert(Type::TypeParameter {
                name: name.into(),
                bound: TypeId::ANY,
            });
        }

        TypeId::ANY
    }

    pub(crate) fn known_type_name(&mut self, name: &str, arguments: Vec<TypeId>) -> Option<TypeId> {
        if let Some(&(_, parameter)) = self
            .position
            .type_parameters
            .iter()
            .rev()
            .find(|(generic, _)| generic == name)
        {
            return Some(parameter);
        }

        if let Some(id) = self.model.type_scope().find(self.position.document, name)
            && let Some(ty) = self.resolve_declaration_type(id, arguments)
        {
            return Some(ty);
        }

        if let Some(class) = self.program.api.class_name(name) {
            return Some(self.types.insert(Type::Class(class)));
        }

        if let Some(slot) = self.model.resolve_variable(self.position.scope, name) {
            let ty = self.model.slot_type(slot);

            if ty == TypeId::UNKNOWN {
                return Some(TypeId::UNKNOWN);
            }

            return Some(self.object_variants(ty).unwrap_or(TypeId::ANY));
        }

        let ty = match name.split_once('.') {
            Some((variable, path)) => self.member_path_type(variable, path)?,
            None => self.imported_export_type(name)?,
        };

        self.object_variants(ty)
    }

    fn member_path_type(&mut self, variable: &str, path: &str) -> Option<TypeId> {
        let slot = self.model.resolve_variable(self.position.scope, variable)?;
        let mut ty = self.model.slot_type(slot);

        for key in path.split('.') {
            ty = self.lookup().member_type(ty, KeyRef::String(key));
        }

        Some(ty)
    }

    /// Imported modules can refer to each other's exported classes by name.
    fn imported_export_type(&mut self, name: &str) -> Option<TypeId> {
        let viewer = self.position.document;
        let exports: Vec<MapId> = (0..self.program.documents.len())
            .filter_map(|index| DocumentIndex::try_from(index).ok())
            .filter(|&document| {
                self.model.type_scope().reach(viewer, document) == Some(TypeReach::Import)
            })
            .filter_map(|document| self.model.map_of(MapOrigin::Exports(document)))
            .collect();
        let mut member_types = Vec::new();

        for map in exports {
            if self
                .model
                .map(map)
                .entries
                .get(&KeyRef::String(name))
                .is_none()
            {
                continue;
            }

            let exports = self.object_type(map);

            member_types.push(self.lookup().member_type(exports, KeyRef::String(name)));
        }

        (!member_types.is_empty()).then(|| self.types.union_all(member_types))
    }

    fn object_variants(&mut self, ty: TypeId) -> Option<TypeId> {
        let objects: Vec<TypeId> = self
            .types
            .variants(ty)
            .filter(|&variant| matches!(self.types.get(variant), Type::Object(_)))
            .collect();

        (!objects.is_empty()).then(|| self.types.union_all(objects))
    }
}
