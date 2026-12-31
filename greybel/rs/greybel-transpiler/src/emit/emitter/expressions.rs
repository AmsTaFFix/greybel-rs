use greybel_core::syntax::greybel::{Bitwise, BitwiseOp};
use greybel_core::syntax::{Call, Index, MapEntry, Member, Unary};
use greybel_core::{Dialect, NodeId, UnaryOp};
use greybel_symbols::names::{BIT_AND, BIT_OR, BITWISE};
use greybel_symbols::{Keyword, Punct};

use super::{EmitFunctions, Emitter};
use crate::emit::{EmitFlags, EmitState};
use crate::error::{Result, TranspileError};

pub(crate) trait EmitExpressions: Emitter {
    fn emit_bitwise(&mut self, state: &mut EmitState<'_>, node: &Bitwise) -> Result<()> {
        let Bitwise {
            operator,
            left,
            right,
        } = *node;

        if state.options().dialect == Dialect::GreyScript {
            if state.options().dev_mode {
                self.emit(state, left, EmitFlags::default())?;
                state.push_fmt(format_args!(
                    "{0}{1}{0}",
                    Self::INFIX_PADDING,
                    operator.as_str()
                ));

                return self.emit(state, right, EmitFlags::default());
            }

            state.push(BITWISE);
            state.push_punct(Punct::LParen);
            state.write_quoted_text(operator.as_str());
            state.push(Self::ARGUMENT_SEPARATOR);
        } else {
            let function = match operator {
                BitwiseOp::Or => BIT_OR,
                BitwiseOp::And => BIT_AND,
                BitwiseOp::ShiftLeft | BitwiseOp::ShiftRight | BitwiseOp::UnsignedShiftRight => {
                    return Err(TranspileError::UnsupportedOperator {
                        file: state.source_label(),
                        operator: operator.as_str(),
                    });
                }
            };

            state.push(function);
            state.push_punct(Punct::LParen);
        }

        self.emit(state, left, EmitFlags::default())?;
        state.push(Self::ARGUMENT_SEPARATOR);
        self.emit(state, right, EmitFlags::default())?;
        state.push_punct(Punct::RParen);

        Ok(())
    }

    fn emit_member_or_constant(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Member,
    ) -> Result<()> {
        match state.constant(id, node) {
            Some(value) => {
                state.push(value);

                Ok(())
            }
            None => self.emit_member(state, node),
        }
    }

    fn emit_index(&mut self, state: &mut EmitState<'_>, node: &Index) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;
        state.push_punct(Punct::LBracket);
        self.emit(state, node.index, EmitFlags::default())?;
        state.push_punct(Punct::RBracket);

        Ok(())
    }

    fn emit_call_arguments(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Call,
    ) -> Result<()> {
        if node.arguments.is_empty() {
            return Ok(());
        }

        state.push_punct(Punct::LParen);

        let deferred_functions = self.emit_items(
            state,
            id,
            state.ast().list(node.arguments),
            Self::ARGUMENT_SEPARATOR,
        )?;

        state.push_punct(Punct::RParen);

        self.emit_deferred_functions(state, &deferred_functions)
    }

    fn emit_unary(&mut self, state: &mut EmitState<'_>, node: &Unary) -> Result<()> {
        match node.operator {
            UnaryOp::Not => {
                state.push_keyword(Keyword::Not);
                state.push(" ");
            }
            UnaryOp::New => {
                state.push_keyword(Keyword::New);
                state.push(" ");
            }
            operator => state.push(operator.as_str()),
        }

        self.emit(state, node.argument, EmitFlags::default())
    }

    fn emit_map_key(&mut self, state: &mut EmitState<'_>, node: &MapEntry) -> Result<()> {
        if node.shorthand {
            let name = state.text(node.key).to_owned();

            state.write_quoted_text(&name);

            return Ok(());
        }

        self.emit(state, node.key, EmitFlags::default())
    }

    fn emit_items(
        &mut self,
        state: &mut EmitState<'_>,
        container: NodeId,
        items: &[NodeId],
        separator: &str,
    ) -> Result<Vec<NodeId>> {
        let mut deferred_functions = Vec::new();

        for (index, &item) in items.iter().enumerate() {
            if index > 0 {
                state.push(separator);
            }

            match state.deferred_function(item, container) {
                Some(function) => {
                    deferred_functions.push(function);

                    let header_flags = EmitFlags {
                        header_only: true,
                        ..EmitFlags::default()
                    };

                    self.emit(state, item, header_flags)?;
                }
                None => self.emit(state, item, EmitFlags::default())?,
            }
        }

        deferred_functions.sort_by_key(|&function| state.end_line(function));

        Ok(deferred_functions)
    }

    fn emit_with_separators(
        &mut self,
        state: &mut EmitState<'_>,
        items: &[NodeId],
        separator: &str,
    ) -> Result<()> {
        for (index, &item) in items.iter().enumerate() {
            if index > 0 {
                state.push(separator);
            }

            self.emit(state, item, EmitFlags::default())?;
        }

        Ok(())
    }
}

impl<E: Emitter> EmitExpressions for E {}
