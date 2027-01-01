use greybel_core::syntax::greybel::{TypeBody, TypeStatement};
use greybel_core::{Ast, NodeKind, Span};
use greybel_symbols::annotations::{TAG_PREFIX, Tag};
use greybel_symbols::names::SELF;
use rustc_hash::FxHashSet;

use crate::annotation::{CommentBlock, DocComment, TypeExpr, type_name_uses};
use crate::diagnostic::DiagnosticKind;
use crate::infer::Inference;
use crate::model::{DocumentIndex, FunctionId, ScopeId};

struct DeclaredNames {
    ranges: Vec<Span>,
    parameters: Vec<String>,
    names: Vec<String>,
}

impl DeclaredNames {
    fn from_comment(block: &CommentBlock) -> Vec<Self> {
        let doc = &block.doc;
        let mut first_lines: Vec<usize> = doc
            .types
            .iter()
            .map(|ty| ty.line)
            .chain(doc.aliases.iter().map(|alias| alias.line))
            .collect();

        first_lines.sort_unstable();

        let range_from = |line: usize| {
            let next_line = first_lines
                .iter()
                .copied()
                .find(|&other| other > line)
                .unwrap_or(block.spans.len());

            Span::new(block.spans[line].start, block.spans[next_line - 1].end)
        };
        let declared_names = |line: usize, parameters: &[String], types: Vec<&TypeExpr>| Self {
            ranges: vec![range_from(line)],
            parameters: parameters
                .iter()
                .chain(doc.templates.iter().map(|template| &template.name))
                .cloned()
                .collect(),
            names: types
                .into_iter()
                .flat_map(TypeExpr::names)
                .map(str::to_owned)
                .collect(),
        };
        let types = doc.types.iter().map(|ty| {
            let member_types = ty.functions.iter().flat_map(|function| {
                function
                    .params
                    .iter()
                    .filter_map(|param| param.ty.as_ref())
                    .chain(function.returns.as_ref())
            });
            let types = ty
                .extends
                .iter()
                .chain(ty.properties.iter().map(|property| &property.ty))
                .chain(member_types)
                .collect();

            declared_names(ty.line, &ty.type_parameters, types)
        });
        let aliases = doc
            .aliases
            .iter()
            .map(|alias| declared_names(alias.line, &alias.type_parameters, vec![&alias.ty]));

        types.chain(aliases).collect()
    }

    fn from_statement(ast: &Ast, statement: &TypeStatement) -> Self {
        let ranges: Vec<Span> = match &statement.body {
            TypeBody::Alias(ty) => vec![*ty],
            TypeBody::Members { base, members } => base
                .iter()
                .copied()
                .chain(members.iter().flat_map(|member| {
                    member
                        .parameters
                        .iter()
                        .flatten()
                        .filter_map(|parameter| parameter.ty)
                        .chain(member.ty)
                }))
                .collect(),
        };
        let types: Vec<TypeExpr> = ranges
            .iter()
            .filter_map(|&range| TypeExpr::parse(ast.slice(range)))
            .collect();

        Self {
            parameters: statement
                .type_parameters
                .iter()
                .map(|&parameter| ast.slice(parameter).to_owned())
                .collect(),
            names: types
                .iter()
                .flat_map(TypeExpr::names)
                .map(str::to_owned)
                .collect(),
            ranges,
        }
    }
}

impl Inference<'_> {
    pub(crate) fn validate_signature_annotations(&mut self) {
        let mut reports: Vec<(DocumentIndex, Span, String)> = Vec::new();
        let mut function_comments: FxHashSet<(DocumentIndex, usize)> = FxHashSet::default();
        let functions: Vec<FunctionId> = self.model.functions().collect();

        for function in functions {
            let data = self.model.function(function);
            let (document, node) = (data.site.document, data.site.node);
            let ast = self.program.ast(document);
            let NodeKind::Function(declaration) = ast.kind(node) else {
                continue;
            };
            let Some(doc) = data.doc.clone() else {
                continue;
            };
            let comments = &self.program.document(document).comments;
            let block = declaration.assignment.and_then(|assignment| {
                comments.block_at(ast.lines().line(ast.span(assignment).start))
            });
            let mut ranges: Vec<Span> = ast
                .list(declaration.parameters)
                .iter()
                .filter_map(|&parameter| {
                    let variable = match ast.kind(parameter) {
                        NodeKind::Assignment(assignment) => assignment.variable,
                        _ => parameter,
                    };

                    ast.type_syntax.parameter(variable)
                })
                .chain(ast.type_syntax.return_type(node))
                .collect();

            if let Some(index) = block {
                let block = &comments.blocks[index];

                function_comments.insert((document, index));
                ranges.extend(
                    block
                        .spans
                        .first()
                        .zip(block.spans.last())
                        .map(|(first, last)| Span::new(first.start, last.end)),
                );

                for (param, span) in block.param_names() {
                    let is_parameter = param.name == SELF
                        || data
                            .parameters
                            .iter()
                            .any(|parameter| parameter.name == param.name);

                    if !is_parameter {
                        reports.push((
                            document,
                            span,
                            format!("\"{}\" is not a parameter of this function.", param.name),
                        ));
                    }
                }
            }

            for name in self.unknown_signature_names(function, &doc) {
                reports.extend(Self::unknown_name_reports(ast, document, &name, &ranges));
            }
        }

        let mut reported_places: FxHashSet<(DocumentIndex, u32)> = reports
            .iter()
            .map(|(document, span, _)| (*document, span.start))
            .collect();

        for report in self.unknown_names_in_declared_types() {
            if reported_places.insert((report.0, report.1.start)) {
                reports.push(report);
            }
        }

        reports.extend(self.detached_signature_tags(&function_comments));

        for (document, span, message) in reports {
            self.report_span(document, DiagnosticKind::InvalidAnnotation, span, message);
        }
    }

    fn unknown_name_reports(
        ast: &Ast,
        document: DocumentIndex,
        name: &str,
        ranges: &[Span],
    ) -> Vec<(DocumentIndex, Span, String)> {
        let message = format!("Cannot find the type \"{name}\".");

        type_name_uses(ast, name)
            .into_iter()
            .filter(|span| {
                ranges
                    .iter()
                    .any(|range| range.start <= span.start && span.end <= range.end)
            })
            .map(|span| (document, span, message.clone()))
            .collect()
    }

    fn unknown_names_in_declared_types(&mut self) -> Vec<(DocumentIndex, Span, String)> {
        let mut reports = Vec::new();
        let previous = (self.position.document, self.position.scope);

        for index in 0..self.program.documents.len() {
            let document =
                DocumentIndex::try_from(index).expect("value fits the target integer type");
            let ast = self.program.ast(document);
            let comments = self.program.document(document).comments;
            let statements =
                ast.type_syntax
                    .declarations()
                    .iter()
                    .filter_map(|&node| match ast.kind(node) {
                        NodeKind::TypeStatement(statement) => {
                            Some(DeclaredNames::from_statement(ast, statement))
                        }
                        _ => None,
                    });
            let declarations: Vec<DeclaredNames> = comments
                .blocks
                .iter()
                .flat_map(DeclaredNames::from_comment)
                .chain(statements)
                .collect();

            self.position.document = document;
            self.position.scope = self.program.top_level_scope(document);

            for declaration in declarations {
                let mut checked_names: FxHashSet<&str> = FxHashSet::default();

                for name in &declaration.names {
                    if checked_names.insert(name)
                        && !declaration.parameters.contains(name)
                        && self.is_unknown_type_name(name)
                    {
                        reports.extend(Self::unknown_name_reports(
                            ast,
                            document,
                            name,
                            &declaration.ranges,
                        ));
                    }
                }
            }
        }

        (self.position.document, self.position.scope) = previous;

        reports
    }

    fn is_unknown_type_name(&mut self, name: &str) -> bool {
        let is_template = name.len() == 1 && name.bytes().all(|byte| byte.is_ascii_uppercase());

        !is_template
            && !Self::is_builtin_type_name(name)
            && self
                .model
                .type_scope()
                .find(self.position.document, name)
                .is_none()
            && self.known_type_name(name, Vec::new()).is_none()
    }

    fn detached_signature_tags(
        &self,
        function_comments: &FxHashSet<(DocumentIndex, usize)>,
    ) -> Vec<(DocumentIndex, Span, String)> {
        let message = format!(
            "{TAG_PREFIX}{} and {TAG_PREFIX}{} need the comment directly above a function.",
            Tag::Param,
            Tag::Returns
        );
        let mut tags = Vec::new();

        for (index, source) in self.program.documents.iter().enumerate() {
            let document =
                DocumentIndex::try_from(index).expect("value fits the target integer type");

            for (block_index, block) in source.comments.blocks.iter().enumerate() {
                let has_signature_tags =
                    !block.doc.params.is_empty() || block.doc.returns.is_some();

                if !has_signature_tags || function_comments.contains(&(document, block_index)) {
                    continue;
                }

                let tag_line = block.text_spans.iter().zip(&block.spans).find(|(text, _)| {
                    source
                        .ast
                        .slice(**text)
                        .trim_start()
                        .strip_prefix(TAG_PREFIX)
                        .and_then(|tag| tag.split_whitespace().next())
                        .and_then(Tag::parse)
                        .is_some_and(|tag| {
                            matches!(tag, Tag::Param | Tag::Params | Tag::Return | Tag::Returns)
                        })
                });

                if let Some((_, &span)) = tag_line {
                    tags.push((document, span, message.clone()));
                }
            }
        }

        tags
    }

    fn unknown_signature_names(&mut self, function: FunctionId, doc: &DocComment) -> Vec<String> {
        let names: Vec<&str> = doc
            .params
            .iter()
            .filter_map(|param| param.ty.as_ref())
            .chain(doc.returns.as_ref())
            .flat_map(|ty| ty.names())
            .collect();
        let mut templates: FxHashSet<String> = FxHashSet::default();
        let mut scope = ScopeId::Function(function);

        while let ScopeId::Function(outer) = scope {
            if let Some(doc) = &self.model.function(outer).doc {
                templates.extend(doc.templates.iter().map(|template| template.name.clone()));
            }

            let next = self.model.outer_scope(scope);

            if next == scope {
                break;
            }

            scope = next;
        }

        let previous = (self.position.document, self.position.scope);

        self.position.document = self.model.function(function).site.document;
        self.position.scope = ScopeId::Function(function);

        let mut unknown: Vec<String> = Vec::new();

        for &name in &names {
            let is_unknown = names.iter().filter(|&&other| other == name).count() == 1
                && !templates.contains(name)
                && self.is_unknown_type_name(name);

            if is_unknown {
                unknown.push(name.to_owned());
            }
        }

        (self.position.document, self.position.scope) = previous;

        unknown
    }
}
