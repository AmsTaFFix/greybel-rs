use greybel_core::NodeId;
use greybel_core::syntax::{Call, Function, Identifier, IdentifierKind, Literal, Member};
use greybel_symbols::delimiters::QUOTE;
use greybel_symbols::names::{LOOP_INDEX_PREFIX, LOOP_INDEX_SUFFIX};
use greybel_symbols::{Keyword, Punct};

use super::{UglifyEmitter, member_flags};
use crate::bundle::multiline_string_helper;
use crate::emit::{EmitExpressions, EmitFlags, EmitFunctions, EmitState, Emitter, LiteralStyle};
use crate::error::Result;

impl Emitter for UglifyEmitter {
    fn preamble(&self, state: &EmitState<'_>) -> Vec<String> {
        self.preamble_lines(state)
    }

    fn runtime_name<'a>(&'a self, name: &'a str) -> &'a str {
        if self.options.disable_namespaces_optimization {
            name
        } else {
            self.minification.rename(name)
        }
    }

    fn end_statement(&mut self, state: &mut EmitState<'_>) {
        if !state.is_line_empty() {
            state.push_eol();
        }
    }

    fn emit_parameters(&mut self, state: &mut EmitState<'_>, parameters: &[NodeId]) -> Result<()> {
        let parameters = state.collect_emitted_parameters(parameters);

        self.with_parameters(state, |this, state| {
            this.emit_with_separators(state, &parameters, Punct::Comma.as_str())
        })
    }

    fn emit_function(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Function,
        flags: EmitFlags,
    ) -> Result<()> {
        state.push_keyword(Keyword::Function);
        self.emit_templates(state, id);

        if !node.parameters.is_empty() || state.written_returns(id).is_some() {
            state.push_punct(Punct::LParen);
            self.emit_parameters(state, state.ast().list(node.parameters))?;
            state.push_punct(Punct::RParen);
        }

        self.emit_return_type(state, id);

        if flags.header_only {
            return Ok(());
        }

        state.push_eol();
        self.emit_function_body(state, node)?;
        state.push_keyword(Keyword::EndFunction);

        Ok(())
    }

    fn emit_identifier(
        &mut self,
        state: &mut EmitState<'_>,
        node: &Identifier,
        flags: EmitFlags,
    ) -> Result<()> {
        let original_name = state.resolve(node.name);

        if self.options.disable_namespaces_optimization {
            state.push(original_name);

            return Ok(());
        }

        if !flags.is_member
            && node.kind == IdentifierKind::Variable
            && let Some(alias) = self.minification.native_alias(original_name)
        {
            state.push(alias);

            return Ok(());
        }

        let name = if !flags.is_member || flags.has_scope_base {
            self.resolved_name(original_name)
        } else {
            original_name
        };

        state.push(name);
        if flags.is_for_loop_variable && name != original_name {
            let index_name = format!("{LOOP_INDEX_PREFIX}{name}{LOOP_INDEX_SUFFIX}");

            self.rename_loop_index(original_name, index_name);
        }

        Ok(())
    }

    fn emit_member(&mut self, state: &mut EmitState<'_>, node: &Member) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;
        state.push_punct(Punct::Dot);

        let flags = member_flags(state, node.base);

        self.emit(state, node.identifier, flags)
    }

    fn emit_call(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Call,
        _flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;

        let Some(argument) = state.has_index_key_argument(node) else {
            return self.emit_call_arguments(state, id, node);
        };

        if let Some(name) = state.string_value(argument) {
            let name = self.minification.rename(&name);

            state.push_punct(Punct::LParen);
            state.write_quoted_text(name);
            state.push_punct(Punct::RParen);

            return Ok(());
        }

        state.push_punct(Punct::LParen);
        self.emit(state, argument, EmitFlags::default())?;
        state.push_punct(Punct::RParen);

        Ok(())
    }

    fn emit_literal(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Literal,
    ) -> Result<()> {
        let source = state.text(id);

        if !self.options.disable_literals_optimization
            && !self.in_parameters
            && let Some(variable) = self.minification.hoisted_variable(node, source)
        {
            state.push(variable);

            return Ok(());
        }

        state.push_literal(
            id,
            node,
            source,
            LiteralStyle::Output,
            self.runtime_name(multiline_string_helper(state.options())),
        );

        Ok(())
    }

    fn require_assignment(&self, _state: &EmitState<'_>, namespace: &str) -> String {
        format!(
            "{}{}{}{QUOTE}{namespace}{QUOTE}{}",
            Punct::Assign,
            self.require_name(),
            Punct::LParen,
            Punct::RParen
        )
    }
}
