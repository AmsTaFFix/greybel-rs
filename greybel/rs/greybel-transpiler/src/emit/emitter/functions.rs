use greybel_core::syntax::{ArrowBody, Function, Identifier, Return};
use greybel_core::{BinaryOp, NodeId, NodeKind, UnaryOp};
use greybel_symbols::literals::NULL;
use greybel_symbols::{Keyword, Punct};

use super::{EmitFeatures, Emitter};
use crate::emit::{EmitFlags, EmitState};
use crate::error::Result;

pub(crate) trait EmitFunctions: Emitter {
    fn emit_deferred_functions(
        &mut self,
        state: &mut EmitState<'_>,
        functions: &[NodeId],
    ) -> Result<()> {
        for &function in functions {
            let NodeKind::Function(node) = state.kind(function) else {
                continue;
            };

            state.push_eol();
            self.emit_function_body(state, node)?;
            state.push_keyword(Keyword::EndFunction);
        }

        Ok(())
    }

    fn emit_function_body(&mut self, state: &mut EmitState<'_>, node: &Function) -> Result<()> {
        self.emit_expression_defaults(state, node)?;

        self.emit_body(state, state.ast().list(node.body))
    }

    fn emit_expression_defaults(
        &mut self,
        state: &mut EmitState<'_>,
        node: &Function,
    ) -> Result<()> {
        for &parameter in state.ast().list(node.parameters) {
            let Some(assignment) = state.expression_default(parameter) else {
                continue;
            };

            self.begin_line(state);
            state.push_keyword(Keyword::If);
            state.push(" ");
            state.push(UnaryOp::AddressOf.as_str());
            self.emit(state, assignment.variable, EmitFlags::default())?;
            state.push_fmt(format_args!(
                "{0}{1}{0}{NULL} ",
                Self::INFIX_PADDING,
                BinaryOp::Equal.as_str()
            ));
            state.push_keyword(Keyword::Then);
            state.push(" ");
            self.emit(state, assignment.variable, EmitFlags::default())?;
            state.push_fmt(format_args!(
                "{0}{1}{0}",
                Self::INFIX_PADDING,
                Punct::Assign
            ));
            self.emit(state, assignment.init, EmitFlags::default())?;
            state.push_eol();
        }

        Ok(())
    }

    fn emit_name(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Identifier,
        flags: EmitFlags,
    ) -> Result<()> {
        self.emit_identifier(state, node, flags)?;
        self.emit_written_type(state, id);

        Ok(())
    }

    fn emit_templates(&mut self, state: &mut EmitState<'_>, function: NodeId) {
        if let Some(template_text) = state.written_templates(function) {
            state.push_fmt(format_args!("<{template_text}>"));
        }
    }

    fn emit_return_type(&mut self, state: &mut EmitState<'_>, function: NodeId) {
        if let Some(return_type) = state.written_returns(function) {
            state.push_fmt(format_args!(": {return_type}"));
        }
    }

    fn emit_arrow(
        &mut self,
        state: &mut EmitState<'_>,
        node: &Function,
        flags: EmitFlags,
    ) -> Result<()> {
        state.push_punct(Punct::LParen);

        for (index, &parameter) in state
            .ast()
            .list(node.parameters)
            .to_vec()
            .iter()
            .enumerate()
        {
            if index > 0 {
                state.push(Self::ARGUMENT_SEPARATOR);
            }

            self.emit(state, parameter, EmitFlags::default())?;
        }

        state.push_punct(Punct::RParen);
        state.push(" ");
        state.push_punct(Punct::Arrow);

        if node.arrow == Some(ArrowBody::Expression) {
            let body = state.ast().list(node.body);

            if let Some(&statement) = body.first()
                && let NodeKind::Return(Return {
                    argument: Some(argument),
                }) = state.kind(statement)
            {
                let argument = *argument;

                state.push(" ");
                self.emit(state, argument, EmitFlags::default())?;
            }

            return Ok(());
        }

        if flags.header_only {
            return Ok(());
        }

        self.emit_arrow_body(state, node)
    }
}

impl<E: Emitter> EmitFunctions for E {}
