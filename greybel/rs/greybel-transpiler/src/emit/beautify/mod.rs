mod comments;
mod emitter;
mod shape;

use greybel_core::{NodeId, NodeKind};
use greybel_symbols::{Keyword, Punct};

use super::{EmitFlags, EmitFunctions, EmitState, Emitter};
use crate::error::Result;
use crate::options::{BeautifyOptions, Indentation};

pub(super) const SHORTHAND_OPERATORS: &[greybel_core::BinaryOp] = &[
    greybel_core::BinaryOp::Add,
    greybel_core::BinaryOp::Subtract,
    greybel_core::BinaryOp::Multiply,
    greybel_core::BinaryOp::Divide,
    greybel_core::BinaryOp::Modulo,
    greybel_core::BinaryOp::Power,
];
pub(super) const MAX_INLINE_ARGUMENTS: usize = 3;
pub(super) const MAX_INLINE_OPERATIONS: usize = 2;

#[derive(Debug, Clone, Default)]
pub struct BeautifyEmitter {
    options: BeautifyOptions,
    indent: usize,
    single_line: bool,
}

impl BeautifyEmitter {
    #[must_use]
    pub fn new(options: BeautifyOptions) -> Self {
        Self {
            options,
            ..Self::default()
        }
    }

    fn indentation(&self) -> Indent {
        match self.options.indentation {
            Indentation::Tab => Indent('\t', self.indent),
            Indentation::Spaces(width) => Indent(' ', width * self.indent),
        }
    }

    fn push_indent(&self, state: &mut EmitState<'_>) {
        state.push_fmt(format_args!("{}", self.indentation()));
    }

    fn with_single_line(
        &mut self,
        state: &mut EmitState<'_>,
        f: impl FnOnce(&mut Self, &mut EmitState<'_>) -> Result<()>,
    ) -> Result<()> {
        let previous_single_line = std::mem::replace(&mut self.single_line, true);
        let result = f(self, state);

        self.single_line = previous_single_line;

        result
    }

    fn with_indent(
        &mut self,
        state: &mut EmitState<'_>,
        f: impl FnOnce(&mut Self, &mut EmitState<'_>) -> Result<()>,
    ) -> Result<()> {
        self.indent += 1;

        let result = f(self, state);

        self.indent -= 1;

        result
    }

    fn emit_function_tail(&mut self, state: &mut EmitState<'_>, function: NodeId) -> Result<()> {
        let NodeKind::Function(node) = state.kind(function) else {
            return Ok(());
        };

        state.push_eol();
        self.with_indent(state, |this, state| this.emit_function_body(state, node))?;
        state.push_fmt(format_args!(
            "{}{}",
            self.indentation(),
            Keyword::EndFunction
        ));
        Self::emit_end_trailing_comments(state, function);

        Ok(())
    }

    fn emit_collection(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        fields: &[NodeId],
        (open_delim, close_delim): (&str, &str),
        sort_deferred: bool,
    ) -> Result<()> {
        let has_comments = Self::has_collection_comments(state, id, fields);

        match fields {
            [] if !has_comments => state.push_fmt(format_args!("{open_delim}{close_delim}")),
            &[field] if !has_comments => {
                let deferred_function = state.deferred_function(field, id);

                state.push_fmt(format_args!("{open_delim} "));

                let flags = EmitFlags {
                    header_only: deferred_function.is_some(),
                    ..EmitFlags::default()
                };

                self.emit(state, field, flags)?;
                state.push_fmt(format_args!(" {close_delim}"));
                if let Some(function) = deferred_function {
                    self.emit_function_tail(state, function)?;
                }
            }
            _ if !self.single_line => {
                self.with_indent(state, |this, state| {
                    state.push(open_delim);
                    Self::emit_open_bracket_comments(state, id);
                    state.push_eol();
                    for &field in fields {
                        if state.is_noop(field) {
                            this.emit_blank_line(state, field);
                            continue;
                        }

                        this.emit_leading_comments(state, field);
                        this.push_indent(state);
                        this.emit(state, field, EmitFlags::default())?;
                        state.push_punct(Punct::Comma);
                        Self::emit_trailing_comments(state, field, None);
                        state.push_eol();
                    }

                    this.emit_close_bracket_comments(state, id);

                    Ok(())
                })?;
                state.push_fmt(format_args!("{}{close_delim}", self.indentation()));
            }
            [] => {
                state.push_fmt(format_args!("{open_delim}{close_delim}"));
                Self::append_collection_comments(state, id, fields);
            }
            _ => {
                state.push_fmt(format_args!("{open_delim} "));

                let mut deferred_functions = Vec::new();
                let last_index = fields.len() - 1;

                for (index, &field) in fields.iter().enumerate() {
                    if state.is_noop(field) {
                        continue;
                    }

                    let function = state.deferred_function(field, id);

                    deferred_functions.extend(function);

                    let flags = EmitFlags {
                        header_only: function.is_some(),
                        ..EmitFlags::default()
                    };

                    self.emit(state, field, flags)?;
                    if index != last_index {
                        state.push_punct(Punct::Comma);
                        state.push(" ");
                    }
                }

                state.push_fmt(format_args!(" {close_delim}"));
                if has_comments {
                    Self::append_collection_comments(state, id, fields);
                }

                if sort_deferred {
                    deferred_functions.sort_by_key(|&function| state.end_line(function));
                }

                for function in deferred_functions {
                    self.emit_function_tail(state, function)?;
                }
            }
        }

        Ok(())
    }

    fn emit_without_parens(&mut self, state: &mut EmitState<'_>, id: NodeId) -> Result<()> {
        self.emit(state, state.unwrap_from_parens(id), EmitFlags::default())
    }

    fn emit_block(
        &mut self,
        state: &mut EmitState<'_>,
        body: &[NodeId],
        end: Keyword,
    ) -> Result<()> {
        state.push_eol();
        self.with_indent(state, |this, state| this.emit_body(state, body))?;
        state.push_fmt(format_args!("{}{end}", self.indentation()));

        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Indent(char, usize);

impl std::fmt::Display for Indent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (0..self.1).try_for_each(|_| std::fmt::Write::write_char(f, self.0))
    }
}
