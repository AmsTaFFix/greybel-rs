use greybel_core::{Ast, NodeId, NodeKind, Span, UnaryOp};
use greybel_documents::SourceFile;
use greybel_symbols::literals::NULL;
use rustc_hash::FxHashMap;

use super::FunctionUse;
use super::precedence::Level;
use super::wrapper::Wrapper;
use crate::ide::module_edit::{ImportingFile, contains, is_variable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parentheses {
    Always,
    WhereNeeded,
}

/// Writes the code of a file with the expression in the place of each use.
pub struct Renderer<'a, 'w> {
    pub file: &'a ImportingFile<'w>,
    pub wrapper: &'a Wrapper<'w>,
    pub uses: &'a FxHashMap<Span, FunctionUse>,
    pub names: &'a FxHashMap<SourceFile, &'w str>,
}

impl<'w> Renderer<'_, 'w> {
    /// The new text of each use that isn't inside another one.
    pub fn replace_uses(&self, parentheses: Parentheses) -> Vec<(Span, String)> {
        self.outer_uses(None)
            .into_iter()
            .map(|(span, function_use)| (span, self.write_use(function_use, parentheses)))
            .collect()
    }

    /// The uses in `area`, or in the whole file, without those inside another one.
    fn outer_uses(&self, area: Option<Span>) -> Vec<(Span, &FunctionUse)> {
        let spans: Vec<Span> = self
            .uses
            .keys()
            .copied()
            .filter(|&span| area.is_none_or(|area| contains(area, span)))
            .collect();
        let mut uses: Vec<(Span, &FunctionUse)> = spans
            .iter()
            .filter(|&&span| {
                !spans
                    .iter()
                    .any(|&other| other != span && contains(other, span))
            })
            .map(|span| (*span, &self.uses[span]))
            .collect();

        uses.sort_by_key(|(span, _)| span.start);

        uses
    }

    pub fn use_at(&self, node: NodeId) -> Option<&FunctionUse> {
        let ast = self.file.ast;

        matches!(ast.kind(node), NodeKind::Call(_) | NodeKind::Member(_))
            .then(|| self.uses.get(&ast.span(node)))
            .flatten()
    }

    /// The name in the file of the module that `node` of the expression names.
    pub fn module_name_at(&self, node: NodeId) -> Option<&'w str> {
        let ast = self.wrapper.member.module.source.ast;
        let name = ast.name(node).filter(|_| is_variable(ast, node))?;
        let module = self.wrapper.module_of(name)?;

        self.names.get(&module.target).copied()
    }

    fn write_use(&self, function_use: &FunctionUse, parentheses: Parentheses) -> String {
        let ast = self.file.ast;
        let text = self.write_expression(function_use, parentheses);

        if function_use.is_statement {
            return text;
        }

        let level = self.expression_level(function_use);
        let is_needed = level.needs_parentheses(ast, function_use.parent, function_use.node);

        wrap(text, is_needed || parentheses == Parentheses::Always)
    }

    /// The expression of the function with the arguments of `function_use`.
    fn write_expression(&self, function_use: &FunctionUse, parentheses: Parentheses) -> String {
        let ast = self.wrapper.member.module.source.ast;
        let root = self.wrapper.expression;
        let span = code_span(ast, root);
        let mut texts: Vec<(Span, String)> = Vec::new();

        for node in ast.descendants(root) {
            let replaced = match ast.kind(node) {
                NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => unary.argument,
                _ => node,
            };

            if let Some(index) = self.wrapper.parameter_of(ast, replaced) {
                let text = self.write_argument(function_use, index, parentheses);
                let level = self.argument_level(function_use, index);
                let is_needed = node != root
                    && self
                        .wrapper
                        .parents
                        .get(&node)
                        .is_some_and(|&parent| level.needs_parentheses(ast, parent, node));
                let is_wrapped = is_needed || node != root && parentheses == Parentheses::Always;

                texts.push((ast.span(node), wrap(text, is_wrapped)));
            } else if let Some(name) = self.module_name_at(node) {
                texts.push((ast.span(node), name.to_owned()));
            }
        }

        replace_texts(ast, span, texts)
    }

    fn write_argument(
        &self,
        function_use: &FunctionUse,
        index: usize,
        parentheses: Parentheses,
    ) -> String {
        let Some(&argument) = function_use.arguments.get(index) else {
            return self.wrapper.parameters[index]
                .default
                .map_or(NULL, |default| {
                    let ast = self.wrapper.member.module.source.ast;

                    ast.slice(code_span(ast, default))
                })
                .to_owned();
        };
        let ast = self.file.ast;
        let span = code_span(ast, argument);

        if let Some(inner) = self.use_at(argument) {
            return self.write_expression(inner, parentheses);
        }

        let texts = self
            .outer_uses(Some(span))
            .into_iter()
            .map(|(span, inner)| (span, self.write_use(inner, parentheses)))
            .collect();

        replace_texts(ast, span, texts)
    }

    fn expression_level(&self, function_use: &FunctionUse) -> Level {
        let ast = self.wrapper.member.module.source.ast;

        match self.wrapper.parameter_of(ast, self.wrapper.expression) {
            Some(index) => self.argument_level(function_use, index),
            None => Level::of(ast, self.wrapper.expression),
        }
    }

    fn argument_level(&self, function_use: &FunctionUse, index: usize) -> Level {
        let ast = self.file.ast;

        match function_use.arguments.get(index) {
            Some(&argument) => match self.use_at(argument) {
                Some(inner) => self.expression_level(inner),
                None => Level::of(ast, argument),
            },
            None => self.wrapper.parameters[index]
                .default
                .map_or(Level::Value, |default| {
                    Level::of(self.wrapper.member.module.source.ast, default)
                }),
        }
    }
}

/// The span of `node` with the sign of a number, which the parser leaves out.
fn code_span(ast: &Ast, node: NodeId) -> Span {
    let span = ast.span(node);

    match ast.kind(node) {
        NodeKind::Literal(literal) if literal.has_negation => {
            let sign = ast.source()[..span.start as usize].rfind('-');
            let start = sign.and_then(|start| u32::try_from(start).ok());

            Span::new(start.unwrap_or(span.start), span.end)
        }
        _ => span,
    }
}

fn wrap(text: String, is_wrapped: bool) -> String {
    if is_wrapped {
        format!("({text})")
    } else {
        text
    }
}

fn replace_texts(ast: &Ast, area: Span, mut texts: Vec<(Span, String)>) -> String {
    let mut result = String::new();
    let mut start = area.start;

    texts.sort_by_key(|(span, _)| (span.start, std::cmp::Reverse(span.end)));

    for (span, text) in texts {
        if span.start < start {
            continue;
        }

        result.push_str(ast.slice(Span::new(start, span.start)));
        result.push_str(&text);
        start = span.end;
    }

    result.push_str(ast.slice(Span::new(start, area.end)));

    result
}
