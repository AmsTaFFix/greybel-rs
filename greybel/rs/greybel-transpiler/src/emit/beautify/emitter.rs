use greybel_core::lexer::NumericLiteral;
use greybel_core::syntax::greybel::{Inject, Switch};
use greybel_core::syntax::{
    Assignment, Call, CallStatement, ComparisonGroup, ElseClause, For, Function, If, IfClause, Isa,
    List, ListItem, Literal, Map, MapEntry, Parenthesis, Slice, While,
};
use greybel_core::{IfClauseKind, LiteralValue, NodeId, NodeKind};
use greybel_symbols::contextual_keywords::SWITCH;
use greybel_symbols::delimiters::{MAP_KEY_SEPARATOR, SLICE_SEPARATOR, STATEMENT_SEPARATOR};
use greybel_symbols::literals::NULL;
use greybel_symbols::{Keyword, Punct};

use super::{BeautifyEmitter, MAX_INLINE_ARGUMENTS, MAX_INLINE_OPERATIONS};
use crate::bundle::multiline_string_helper;
use crate::emit::{
    EmitExpressions, EmitFeatures, EmitFlags, EmitFunctions, EmitOutput, EmitState, EmitStatements,
    Emitter, LiteralStyle,
};
use crate::error::Result;

impl Emitter for BeautifyEmitter {
    const ARGUMENT_SEPARATOR: &'static str = ", ";
    const INFIX_PADDING: &'static str = " ";
    const RETAINS_COMMENTS: bool = true;

    fn separate_statements(&mut self, state: &mut EmitState<'_>) {
        state.push_eol();
        self.push_indent(state);
    }

    fn emit_switch(&mut self, state: &mut EmitState<'_>, node: &Switch) -> Result<()> {
        state.push(SWITCH);
        state.push(" ");
        self.emit_without_parens(state, node.subject)?;
        state.push_eol();
        self.with_indent(state, |this, state| {
            for case in &node.cases {
                this.push_indent(state);
                this.emit_switch_case(state, case)?;
                state.push_eol();
                this.with_indent(state, |this, state| {
                    this.emit_body(state, state.ast().list(case.body))
                })?;
            }

            if let Some(fallback) = node.fallback {
                this.push_indent(state);
                state.push_keyword(Keyword::Else);
                state.push_eol();
                this.with_indent(state, |this, state| {
                    this.emit_body(state, state.ast().list(fallback))
                })?;
            }

            Ok(())
        })?;
        state.push_fmt(format_args!("{}{}", self.indentation(), Keyword::EndSwitch));

        Ok(())
    }

    fn emit_block_body(
        &mut self,
        state: &mut EmitState<'_>,
        body: &[NodeId],
        end: Keyword,
    ) -> Result<()> {
        state.push_eol();
        self.with_indent(state, |this, state| this.emit_body(state, body))?;
        state.push_fmt(format_args!("{}{}", self.indentation(), end));

        Ok(())
    }

    fn emit_arrow_body(&mut self, state: &mut EmitState<'_>, node: &Function) -> Result<()> {
        state.push_eol();
        self.with_indent(state, |this, state| this.emit_function_body(state, node))?;
        state.push_fmt(format_args!(
            "{}{}",
            self.indentation(),
            Keyword::EndFunction
        ));

        Ok(())
    }

    fn emit_block_source(&mut self, state: &mut EmitState<'_>, id: NodeId) {
        let text = state.text(id).to_owned();
        let mut lines = text.lines();

        state.push(lines.next().unwrap_or_default().trim_end());

        for line in lines {
            let line = line.trim();

            state.push_eol();

            if line.is_empty() {
                continue;
            }

            if line.starts_with(Keyword::End.as_str()) {
                self.push_indent(state);
            } else {
                self.indent += 1;
                self.push_indent(state);
                self.indent -= 1;
            }

            state.push(line);
        }
    }

    fn finish(&self, output: EmitOutput) -> String {
        let mut text = String::with_capacity(output.text_len());

        for (index, (code, comment)) in output.lines().enumerate() {
            if index > 0 {
                text.push('\n');
            }

            let is_blank = code.trim().is_empty();

            if !is_blank {
                text.push_str(code);
            }

            if !comment.is_empty() {
                if !is_blank {
                    text.push(' ');
                }

                text.push_str(comment);
            }
        }

        text
    }

    fn emit_body(&mut self, state: &mut EmitState<'_>, body: &[NodeId]) -> Result<()> {
        for &item in body {
            if state.is_omitted(item) {
                continue;
            }

            if state.is_noop(item) {
                self.emit_blank_line(state, item);
                continue;
            }

            self.emit_leading_comments(state, item);
            self.push_indent(state);

            let first_line = state.line_count();
            let statement_flags = EmitFlags {
                is_command: true,
                ..EmitFlags::default()
            };

            self.emit(state, item, statement_flags)?;
            if state.line_count() > first_line && state.is_block_statement(item) {
                Self::emit_trailing_comments(state, item, Some(first_line));
                Self::emit_end_trailing_comments(state, item);
            } else {
                Self::emit_trailing_comments(state, item, None);
            }

            state.push_eol();
        }

        Ok(())
    }

    fn emit_parenthesis(
        &mut self,
        state: &mut EmitState<'_>,
        node: &Parenthesis,
        flags: EmitFlags,
    ) -> Result<()> {
        state.push_punct(Punct::LParen);

        let inner_flags = EmitFlags {
            logical_continuation: flags.logical_continuation,
            ..EmitFlags::default()
        };

        self.emit(state, node.expression, inner_flags)?;
        state.push_punct(Punct::RParen);

        Ok(())
    }

    fn emit_assignment(
        &mut self,
        state: &mut EmitState<'_>,
        _id: NodeId,
        node: &Assignment,
        _flags: EmitFlags,
    ) -> Result<()> {
        if state.options().dev_mode
            && let Some(declaration) = node.declaration
        {
            state.push(declaration.as_str());
            state.push(" ");
        }

        self.emit(state, node.variable, EmitFlags::default())?;
        if let Some(binary) = state.shorthand(node) {
            state.push_fmt(format_args!(
                " {}{} ",
                binary.operator.as_str(),
                Punct::Assign
            ));

            return self.emit_without_parens(state, binary.right);
        }

        state.push(" ");
        state.push_punct(Punct::Assign);
        state.push(" ");

        self.emit(state, node.init, EmitFlags::default())
    }

    fn emit_function(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Function,
        flags: EmitFlags,
    ) -> Result<()> {
        if node.parameters.is_empty() && state.written_returns(id).is_none() {
            state.push_keyword(Keyword::Function);
            self.emit_templates(state, id);
        } else {
            self.with_single_line(state, |this, state| {
                let parameters =
                    state.collect_emitted_parameters(state.ast().list(node.parameters));

                state.push_keyword(Keyword::Function);
                this.emit_templates(state, id);
                state.push_punct(Punct::LParen);
                this.emit_with_separators(state, &parameters, ", ")?;
                state.push_punct(Punct::RParen);
                this.emit_return_type(state, id);

                Ok(())
            })?;
        }

        if flags.header_only {
            return Ok(());
        }

        state.push_eol();
        self.with_indent(state, |this, state| this.emit_function_body(state, node))?;
        state.push_fmt(format_args!(
            "{}{}",
            self.indentation(),
            Keyword::EndFunction
        ));

        Ok(())
    }

    fn begin_line(&mut self, state: &mut EmitState<'_>) {
        self.push_indent(state);
    }

    fn emit_map(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Map) -> Result<()> {
        self.emit_collection(
            state,
            id,
            state.ast().list(node.fields),
            (Punct::LBrace.as_str(), Punct::RBrace.as_str()),
            false,
        )
    }

    fn emit_map_entry(
        &mut self,
        state: &mut EmitState<'_>,
        node: &MapEntry,
        flags: EmitFlags,
    ) -> Result<()> {
        if node.shorthand && state.options().dev_mode {
            return self.emit(state, node.value, flags);
        }

        self.emit_map_key(state, node)?;
        state.push(MAP_KEY_SEPARATOR);
        state.push(" ");

        self.emit(state, node.value, flags)
    }

    fn emit_list(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &List) -> Result<()> {
        self.emit_collection(
            state,
            id,
            state.ast().list(node.items),
            (Punct::LBracket.as_str(), Punct::RBracket.as_str()),
            true,
        )
    }

    fn emit_list_item(
        &mut self,
        state: &mut EmitState<'_>,
        node: &ListItem,
        flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.value, flags)
    }

    fn emit_literal(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Literal,
    ) -> Result<()> {
        if state.options().dev_mode
            && matches!(node.value, LiteralValue::Number(_))
            && !NumericLiteral::is_plain(state.text(id))
        {
            let sign = if node.has_negation { "-" } else { "" };
            let text = format!("{sign}{}", state.text(id));

            state.push(&text);

            return Ok(());
        }

        state.push_literal(
            id,
            node,
            state.text(id),
            LiteralStyle::Value,
            self.runtime_name(multiline_string_helper(state.options())),
        );

        Ok(())
    }

    fn emit_while(&mut self, state: &mut EmitState<'_>, node: &While) -> Result<()> {
        state.push_keyword(Keyword::While);
        state.push(" ");
        self.with_single_line(state, |this, state| {
            this.emit(state, node.condition, EmitFlags::default())
        })?;

        self.emit_block(state, state.ast().list(node.body), Keyword::EndWhile)
    }

    fn emit_call_statement(
        &mut self,
        state: &mut EmitState<'_>,
        node: &CallStatement,
        _flags: EmitFlags,
    ) -> Result<()> {
        let command_flags = EmitFlags {
            is_command: true,
            ..EmitFlags::default()
        };

        self.emit(state, node.expression, command_flags)
    }

    fn emit_call(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Call,
        flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;
        if node.arguments.is_empty() {
            return Ok(());
        }

        let mut deferred_functions: Vec<NodeId> = state
            .ast()
            .list(node.arguments)
            .iter()
            .filter_map(|&argument| state.deferred_function(argument, id))
            .collect();

        if node.arguments.len() > MAX_INLINE_ARGUMENTS
            && !self.single_line
            && deferred_functions.is_empty()
        {
            self.with_indent(state, |this, state| {
                state.push_punct(Punct::LParen);
                state.push_eol();

                let last_index = node.arguments.len() - 1;

                for (index, &argument) in state.ast().list(node.arguments).iter().enumerate() {
                    this.push_indent(state);
                    this.emit(state, argument, EmitFlags::default())?;
                    if index != last_index {
                        state.push_punct(Punct::Comma);
                        state.push_eol();
                    }
                }

                Ok(())
            })?;
            state.push_punct(Punct::RParen);

            return Ok(());
        }

        let is_command = flags.is_command && !self.options.retain_parentheses;

        if is_command {
            state.push(" ");
        } else {
            state.push_punct(Punct::LParen);
        }

        for (index, &argument) in state.ast().list(node.arguments).iter().enumerate() {
            if index > 0 {
                state.push_punct(Punct::Comma);
                state.push(" ");
            }

            let argument_flags = EmitFlags {
                header_only: deferred_functions.contains(&state.unwrap_value(argument)),
                ..EmitFlags::default()
            };

            self.emit(state, argument, argument_flags)?;
        }

        if !is_command {
            state.push_punct(Punct::RParen);
        }

        deferred_functions.sort_by_key(|&function| state.end_line(function));
        for function in deferred_functions {
            self.emit_function_tail(state, function)?;
        }

        Ok(())
    }

    fn emit_slice(&mut self, state: &mut EmitState<'_>, node: &Slice) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;
        state.push_punct(Punct::LBracket);
        self.emit(state, node.left, EmitFlags::default())?;
        state.push(" ");
        state.push(SLICE_SEPARATOR);
        state.push(" ");
        self.emit(state, node.right, EmitFlags::default())?;
        state.push_punct(Punct::RBracket);

        Ok(())
    }

    fn emit_if(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &If) -> Result<()> {
        let shorthand = state.is_shorthand(id, node.shorthand);

        for (index, &clause) in state.ast().list(node.clauses).iter().enumerate() {
            if shorthand && index > 0 {
                state.push(" ");
            }

            self.emit(state, clause, EmitFlags::default())?;
        }

        if !shorthand {
            state.push_fmt(format_args!("{}{}", self.indentation(), Keyword::EndIf));
        }

        Ok(())
    }

    fn emit_if_clause(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &IfClause,
    ) -> Result<()> {
        let keyword = match node.kind {
            IfClauseKind::If => Keyword::If,
            IfClauseKind::ElseIf => Keyword::ElseIf,
        };

        if state.is_shorthand(id, node.shorthand) {
            state.push_keyword(keyword);
            state.push(" ");
            self.emit_without_parens(state, node.condition)?;
            state.push(" ");
            state.push_keyword(Keyword::Then);
            state.push(" ");

            return self.emit_first(state, state.ast().list(node.body));
        }

        if node.kind == IfClauseKind::ElseIf {
            self.push_indent(state);
        }

        state.push_keyword(keyword);
        state.push(" ");
        self.emit_without_parens(state, node.condition)?;
        state.push(" ");
        state.push_keyword(Keyword::Then);
        Self::emit_trailing_comments(state, id, None);
        state.push_eol();

        self.with_indent(state, |this, state| {
            this.emit_body(state, state.ast().list(node.body))
        })
    }

    fn emit_else_clause(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &ElseClause,
    ) -> Result<()> {
        if state.is_shorthand(id, node.shorthand) {
            state.push_keyword(Keyword::Else);
            state.push(" ");

            return self.emit_first(state, state.ast().list(node.body));
        }

        state.push_fmt(format_args!("{}{}", self.indentation(), Keyword::Else));
        Self::emit_trailing_comments(state, id, None);
        state.push_eol();

        self.with_indent(state, |this, state| {
            this.emit_body(state, state.ast().list(node.body))
        })
    }

    fn emit_for(&mut self, state: &mut EmitState<'_>, node: &For) -> Result<()> {
        state.push_keyword(Keyword::For);
        state.push(" ");

        if state.options().dev_mode
            && let Some(header) = node.header
        {
            let header_text = state.ast().slice(header.span).to_owned();

            state.push(&header_text);
            state.push(" ");
            state.push_keyword(Keyword::In);
            state.push(" ");
            self.emit_without_parens(state, node.sequence)?;

            return self.emit_block(
                state,
                &state.ast().list(node.body)[header.prelude..],
                Keyword::EndFor,
            );
        }

        self.emit_without_parens(state, node.variable)?;
        state.push(" ");
        state.push_keyword(Keyword::In);
        state.push(" ");
        self.emit_without_parens(state, node.sequence)?;

        self.emit_block(state, state.ast().list(node.body), Keyword::EndFor)
    }

    fn emit_isa(&mut self, state: &mut EmitState<'_>, node: &Isa, flags: EmitFlags) -> Result<()> {
        let inner_flags = EmitFlags {
            logical_continuation: flags.logical_continuation,
            ..EmitFlags::default()
        };

        self.emit(state, node.left, inner_flags)?;
        state.push(" ");
        state.push_keyword(Keyword::Isa);
        state.push(" ");

        self.emit(state, node.right, inner_flags)
    }

    fn enter_operation(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        flags: EmitFlags,
    ) -> EmitFlags {
        let NodeKind::Logical(node) = state.kind(id) else {
            return EmitFlags::default();
        };

        if state.count_operations(node.right) <= MAX_INLINE_OPERATIONS {
            return EmitFlags {
                logical_continuation: flags.logical_continuation,
                ..EmitFlags::default()
            };
        }

        self.indent += usize::from(!flags.logical_continuation);

        EmitFlags {
            logical_continuation: true,
            ..EmitFlags::default()
        }
    }

    fn finish_operation(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        flags: EmitFlags,
    ) -> Result<()> {
        let node = match state.kind(id) {
            NodeKind::Binary(node) => {
                state.push_fmt(format_args!(" {} ", node.operator.as_str()));

                return self.emit(state, node.right, EmitFlags::default());
            }
            NodeKind::Logical(node) => node,
            _ => return Ok(()),
        };

        state.push_fmt(format_args!(" {} ", node.operator.as_str()));

        if state.count_operations(node.right) <= MAX_INLINE_OPERATIONS {
            let inner_flags = EmitFlags {
                logical_continuation: flags.logical_continuation,
                ..EmitFlags::default()
            };

            return self.emit(state, node.right, inner_flags);
        }

        let inner_flags = EmitFlags {
            logical_continuation: true,
            ..EmitFlags::default()
        };

        state.push_eol();
        self.push_indent(state);

        let result = self.emit(state, node.right, inner_flags);

        self.indent -= usize::from(!flags.logical_continuation);

        result
    }

    fn emit_comparison_group(
        &mut self,
        state: &mut EmitState<'_>,
        node: &ComparisonGroup,
    ) -> Result<()> {
        let Some((&first_expression, remainder)) = state.ast().list(node.expressions).split_first()
        else {
            return Ok(());
        };

        self.emit(state, first_expression, EmitFlags::default())?;
        for (operator, &expression) in node.operators.iter().zip(remainder) {
            state.push_fmt(format_args!(" {} ", operator.as_str()));
            self.emit(state, expression, EmitFlags::default())?;
        }

        Ok(())
    }

    fn emit_inject(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Inject) -> Result<()> {
        let content = state
            .module()
            .filter(|_| !state.options().dev_mode)
            .map(|module| module.injection(id));

        match content {
            None => {
                let text = state.read(node.path);

                state.push_keyword(Keyword::Inject);
                state.push(" ");
                state.write_quoted_text(&text);
                state.push(STATEMENT_SEPARATOR);
            }
            Some(Some(content)) => state.push_injection(
                id,
                content,
                self.runtime_name(multiline_string_helper(state.options())),
            ),
            Some(None) => state.push(NULL),
        }

        Ok(())
    }
}
