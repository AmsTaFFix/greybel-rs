use greybel_core::{NodeKind, Span};
use greybel_symbols::annotations::{TAG_PREFIX, Tag};
use greybel_symbols::names::SELF;
use rustc_hash::FxHashSet;

use crate::annotation::{DocComment, type_name_uses};
use crate::diagnostic::DiagnosticKind;
use crate::infer::Inference;
use crate::model::{DocumentIndex, FunctionId, ScopeId};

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
                let message = format!("Cannot find the type \"{name}\".");

                reports.extend(
                    type_name_uses(ast, &name)
                        .into_iter()
                        .filter(|span| {
                            ranges
                                .iter()
                                .any(|range| range.start <= span.start && span.end <= range.end)
                        })
                        .map(|span| (document, span, message.clone())),
                );
            }
        }

        reports.extend(self.detached_signature_tags(&function_comments));

        for (document, span, message) in reports {
            self.report_span(document, DiagnosticKind::InvalidAnnotation, span, message);
        }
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
            let is_template = name.len() == 1 && name.bytes().all(|byte| byte.is_ascii_uppercase());
            let is_unknown = !is_template
                && names.iter().filter(|&&other| other == name).count() == 1
                && !templates.contains(name)
                && !Self::is_builtin_type_name(name)
                && self
                    .model
                    .type_scope()
                    .find(self.position.document, name)
                    .is_none()
                && self.known_type_name(name, Vec::new()).is_none();

            if is_unknown {
                unknown.push(name.to_owned());
            }
        }

        (self.position.document, self.position.scope) = previous;

        unknown
    }
}
