use greybel_core::ast::NodeList;
use greybel_core::syntax::Literal;
use greybel_core::syntax::greybel::{
    Assert, AssertedType, Class, ClassMember, Enum, SwitchCase, Template, TypeAssertion,
};
use greybel_core::{ColumnSettings, LiteralValue, NodeId, NodeKind};
use greybel_symbols::contextual_keywords::{
    AS, ASSERT, CASE, CLASS, EXPORT, EXTENDS, IMPLEMENTS, IS, PRIVATE, STATIC,
};
use greybel_symbols::delimiters::{ESCAPED_QUOTE, QUOTE, SLICE_SEPARATOR};
use greybel_symbols::names::EXIT;
use greybel_symbols::{Keyword, Punct};

use super::{EmitExpressions, EmitFunctions, EmitStatements, Emitter};
use crate::emit::{EmitFlags, EmitState};
use crate::error::{Result, TranspileError};

const LINE_BREAK_CHARACTER: &str = "char(10)";

pub(crate) trait EmitFeatures: Emitter {
    fn emit_spread_collection(
        &mut self,
        state: &mut EmitState<'_>,
        fields: NodeList,
        (open_punct, close_punct): (Punct, Punct),
    ) -> Result<()> {
        let fields = state.ast().list(fields).to_vec();
        let plus = format!("{0}+{0}", Self::INFIX_PADDING);
        let mut index = 0;

        state.push_punct(Punct::LParen);

        if matches!(state.kind(fields[0]), NodeKind::Spread(_)) {
            state.push_punct(open_punct);
            state.push_punct(close_punct);
        }

        while index < fields.len() {
            if index > 0 || matches!(state.kind(fields[0]), NodeKind::Spread(_)) {
                state.push(&plus);
            }

            if let NodeKind::Spread(spread) = state.kind(fields[index]) {
                let argument = spread.argument;

                if state.is_operand(argument) {
                    self.emit(state, argument, EmitFlags::default())?;
                } else {
                    state.push_punct(Punct::LParen);
                    self.emit(state, argument, EmitFlags::default())?;
                    state.push_punct(Punct::RParen);
                }

                index += 1;

                continue;
            }

            let end = fields[index..]
                .iter()
                .position(|&field| matches!(state.kind(field), NodeKind::Spread(_)))
                .map_or(fields.len(), |offset| index + offset);

            state.push_punct(open_punct);

            for (position, &field) in fields[index..end].iter().enumerate() {
                if position > 0 {
                    state.push(Self::ARGUMENT_SEPARATOR);
                }

                self.emit(state, field, EmitFlags::default())?;
            }

            state.push_punct(close_punct);
            index = end;
        }

        state.push_punct(Punct::RParen);

        Ok(())
    }

    fn emit_template(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Template,
    ) -> Result<()> {
        if state.options().dev_mode {
            let text = state.text(id).to_owned();

            state.push(&text);

            return Ok(());
        }

        let source = state.ast().source();
        let text_segments: Vec<String> = node
            .texts
            .iter()
            .map(|&span| Template::text(source, span).into_owned())
            .collect();
        let expressions = state.ast().list(node.expressions).to_vec();
        let plus = format!("{0}+{0}", Self::INFIX_PADDING);
        let mut is_first = true;
        let needs_concatenation =
            !expressions.is_empty() || text_segments.iter().any(|segment| segment.contains('\n'));
        let needs_parentheses = needs_concatenation && state.is_concatenation_operand(id);

        if needs_parentheses {
            state.push_punct(Punct::LParen);
        }

        for (index, segment) in text_segments.iter().enumerate() {
            if !segment.is_empty()
                || (index == 0 && !expressions.is_empty())
                || text_segments.len() == 1
            {
                if !is_first {
                    state.push(&plus);
                }

                Self::push_template_text(state, segment, &plus);
                is_first = false;
            }

            if let Some(&expression) = expressions.get(index) {
                if !is_first {
                    state.push(&plus);
                }

                state.push_punct(Punct::LParen);
                self.emit(state, expression, EmitFlags::default())?;
                state.push_punct(Punct::RParen);
                is_first = false;
            }
        }

        if needs_parentheses {
            state.push_punct(Punct::RParen);
        }

        Ok(())
    }

    fn emit_assert(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Assert) -> Result<()> {
        if state.options().dev_mode {
            state.push(ASSERT);
            state.push(" ");
            self.emit(state, node.condition, EmitFlags::default())?;

            if let Some(message) = node.message {
                state.push(Self::ARGUMENT_SEPARATOR);
                self.emit(state, message, EmitFlags::default())?;
            }

            return Ok(());
        }

        if Assert::is_removed(&state.options().environment) {
            return Ok(());
        }

        state.push_keyword(Keyword::If);
        state.push(" ");
        state.push_keyword(Keyword::Not);
        state.push(" ");
        state.push_punct(Punct::LParen);
        self.emit(state, node.condition, EmitFlags::default())?;
        state.push_punct(Punct::RParen);
        state.push(" ");
        state.push_keyword(Keyword::Then);
        state.push(" ");
        state.push(EXIT);
        state.push_punct(Punct::LParen);

        match node.message {
            Some(message) => self.emit(state, message, EmitFlags::default())?,
            None => {
                let message = Assert::default_message(&node.filename, state.start_line(id));

                state.write_quoted_text(&message);
            }
        }

        state.push_punct(Punct::RParen);

        Ok(())
    }

    fn emit_statement_sugar(&mut self, state: &mut EmitState<'_>, id: NodeId) -> Result<()> {
        let statements = match state.kind(id) {
            NodeKind::Export(node) if state.options().dev_mode => {
                state.push(EXPORT);
                state.push(" ");

                return self.emit(state, node.assignment, EmitFlags::default());
            }
            NodeKind::Switch(node) if state.options().dev_mode => {
                return self.emit_switch(state, node);
            }
            NodeKind::Class(node) if state.options().dev_mode => {
                return self.emit_class(state, node);
            }
            NodeKind::DestructuringAssignment(_) | NodeKind::TypeStatement(_)
                if state.options().dev_mode =>
            {
                self.emit_block_source(state, id);

                return Ok(());
            }
            NodeKind::Export(node) => node.statements,
            NodeKind::Switch(node) => node.statements,
            NodeKind::DestructuringAssignment(node) => node.statements,
            NodeKind::Class(node) => node.statements,
            _ => return Ok(()),
        };
        let statements = state.ast().list(statements).to_vec();

        self.emit_statements(state, &statements)
    }

    fn emit_type_assertion(
        &mut self,
        state: &mut EmitState<'_>,
        node: &TypeAssertion,
        flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.expression, flags)?;

        if state.options().dev_mode {
            match node.target {
                AssertedType::NonNull => state.push(Punct::Exclamation.as_str()),
                AssertedType::Type(span) => {
                    let type_text = state.ast().slice(span).to_owned();

                    state.push_fmt(format_args!(" {AS} {type_text}"));
                }
            }
        }

        Ok(())
    }

    fn emit_written_type(&mut self, state: &mut EmitState<'_>, id: NodeId) {
        if let Some(type_text) = state.written_type(id) {
            state.push_fmt(format_args!(": {type_text}"));
        }
    }

    fn emit_class(&mut self, state: &mut EmitState<'_>, node: &Class) -> Result<()> {
        state.enter_class(node);

        if node.has_export {
            state.push(EXPORT);
            state.push(" ");
        }

        if node.is_anonymous {
            self.emit(state, node.name, EmitFlags::default())?;
            state.push(Self::INFIX_PADDING);
            state.push_punct(Punct::Assign);
            state.push(Self::INFIX_PADDING);
            state.push(CLASS);
        } else {
            state.push(CLASS);
            state.push(" ");
            self.emit(state, node.name, EmitFlags::default())?;
        }

        if let Some(base) = node.base {
            state.push_fmt(format_args!(" {EXTENDS} "));
            self.emit(state, base, EmitFlags::default())?;
        }

        for (index, &name) in node.implements.iter().enumerate() {
            if index == 0 {
                state.push_fmt(format_args!(" {IMPLEMENTS} "));
            } else {
                state.push(Self::ARGUMENT_SEPARATOR);
            }

            let name = state.ast().slice(name).to_owned();

            state.push(&name);
        }

        self.emit_block_body(state, state.ast().list(node.body), Keyword::EndClass)
    }

    fn emit_class_member(&mut self, state: &mut EmitState<'_>, member: ClassMember) -> Result<()> {
        let NodeKind::Assignment(assignment) = state.kind(member.assignment) else {
            return Ok(());
        };
        let NodeKind::Member(target) = state.kind(assignment.variable) else {
            return Ok(());
        };

        if member.private {
            state.push_fmt(format_args!("{PRIVATE} "));
        }

        if member.is_static {
            state.push_fmt(format_args!("{STATIC} "));
        }

        let name_flags = EmitFlags {
            is_member: true,
            ..EmitFlags::default()
        };

        self.emit(state, target.identifier, name_flags)?;

        if member.method
            && let NodeKind::Function(function) = state.kind(assignment.init)
        {
            let parameters =
                state.collect_emitted_parameters(state.ast().list(function.parameters));

            state.push_punct(Punct::LParen);

            self.emit_with_separators(state, &parameters, Self::ARGUMENT_SEPARATOR)?;
            state.push_punct(Punct::RParen);
            self.emit_return_type(state, assignment.init);

            let body = state.written_body(assignment.init).unwrap_or(function.body);

            return self.emit_block_body(state, state.ast().list(body), Keyword::EndFunction);
        }

        state.push(Self::INFIX_PADDING);
        state.push_punct(Punct::Assign);
        state.push(Self::INFIX_PADDING);

        self.emit(state, assignment.init, EmitFlags::default())
    }

    fn emit_expansions(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        flags: EmitFlags,
    ) -> Result<bool> {
        let expansions = &state.ast().expansions;

        if let Some(statements) = expansions.instead(id) {
            let statements = state.ast().list(statements).to_vec();

            self.emit_statements(state, &statements)?;

            return Ok(true);
        }

        if let Some(value) = expansions.value(id) {
            self.emit(state, value, flags)?;

            return Ok(true);
        }

        if let Some(statements) = expansions.before(id) {
            let statements = state.ast().list(statements).to_vec();

            self.emit_statements(state, &statements)?;
            self.separate_statements(state);
        }

        Ok(false)
    }

    fn is_value_expression(state: &EmitState<'_>, id: NodeId) -> bool {
        match state.kind(id) {
            NodeKind::Ternary(_) | NodeKind::Coalesce(_) => true,
            NodeKind::Member(node) => node.optional,
            NodeKind::Index(node) => node.optional,
            NodeKind::Slice(node) => node.optional,
            NodeKind::Call(node) => node.optional,
            _ => false,
        }
    }

    fn emit_value_expression(&mut self, state: &mut EmitState<'_>, id: NodeId) -> Result<()> {
        if !state.options().dev_mode {
            let position = state
                .ast()
                .lines()
                .position(state.ast().span(id).start, ColumnSettings::default());

            return Err(TranspileError::UnexpandedValue {
                file: state.source_label(),
                line: position.line,
                column: position.character + 1,
            });
        }

        let padding = Self::INFIX_PADDING;

        match state.kind(id) {
            NodeKind::Ternary(node) => {
                self.emit(state, node.condition, EmitFlags::default())?;
                state.push_fmt(format_args!("{padding}{}{padding}", Punct::Conditional));
                self.emit(state, node.then_branch, EmitFlags::default())?;
                state.push_fmt(format_args!("{padding}{SLICE_SEPARATOR}{padding}"));

                self.emit(state, node.else_branch, EmitFlags::default())
            }
            NodeKind::Coalesce(node) => {
                self.emit(state, node.left, EmitFlags::default())?;
                state.push_fmt(format_args!("{padding}{}{padding}", Punct::Coalesce));

                self.emit(state, node.right, EmitFlags::default())
            }
            NodeKind::Member(node) => {
                self.emit(state, node.base, EmitFlags::default())?;
                state.push_punct(Punct::OptionalDot);

                let identifier_flags = EmitFlags {
                    is_member: true,
                    ..EmitFlags::default()
                };

                self.emit(state, node.identifier, identifier_flags)
            }
            NodeKind::Index(node) => {
                self.emit(state, node.base, EmitFlags::default())?;
                state.push_punct(Punct::OptionalDot);
                state.push_punct(Punct::LBracket);
                self.emit(state, node.index, EmitFlags::default())?;
                state.push_punct(Punct::RBracket);

                Ok(())
            }
            NodeKind::Slice(node) => {
                self.emit(state, node.base, EmitFlags::default())?;
                state.push_punct(Punct::OptionalDot);
                state.push_punct(Punct::LBracket);
                self.emit(state, node.left, EmitFlags::default())?;
                state.push(SLICE_SEPARATOR);
                self.emit(state, node.right, EmitFlags::default())?;
                state.push_punct(Punct::RBracket);

                Ok(())
            }
            NodeKind::Call(node) => {
                self.emit(state, node.base, EmitFlags::default())?;
                state.push_punct(Punct::OptionalDot);
                state.push_punct(Punct::LParen);

                for (index, &argument) in state.ast().list(node.arguments).iter().enumerate() {
                    if index > 0 {
                        state.push(Self::ARGUMENT_SEPARATOR);
                    }

                    self.emit(state, argument, EmitFlags::default())?;
                }

                state.push_punct(Punct::RParen);

                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn emit_switch_case(&mut self, state: &mut EmitState<'_>, case: &SwitchCase) -> Result<()> {
        state.push(CASE);
        state.push(" ");

        if case.type_case {
            state.push(IS);
            state.push(" ");
        }

        for (index, &value) in case.values.iter().enumerate() {
            if index > 0 {
                state.push(Self::ARGUMENT_SEPARATOR);
            }

            self.emit(state, value, EmitFlags::default())?;
        }

        Ok(())
    }

    fn emit_enum(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Enum) -> Result<()> {
        if state.options().dev_mode {
            self.emit_block_source(state, id);

            return Ok(());
        }

        let NodeKind::Assignment(assignment) = state.kind(node.assignment) else {
            return Ok(());
        };
        let (variable, init) = (assignment.variable, assignment.init);
        let NodeKind::Map(map) = state.kind(init) else {
            return Ok(());
        };
        let entries = state.ast().list(map.fields).to_vec();
        let padding = Self::INFIX_PADDING;

        self.emit(state, variable, EmitFlags::default())?;
        state.push_fmt(format_args!("{padding}={padding}"));
        state.push_punct(Punct::LBrace);

        for (index, &entry) in entries.iter().enumerate() {
            let NodeKind::MapEntry(entry) = state.kind(entry) else {
                continue;
            };
            let (key, value) = (entry.key, entry.value);

            if index > 0 {
                state.push_fmt(format_args!(",{padding}"));
            }

            let name = state.text(key).to_owned();

            state.write_quoted_text(&name);
            state.push_fmt(format_args!(":{padding}"));

            match state.kind(value) {
                NodeKind::Literal(Literal {
                    value: LiteralValue::Number(number),
                    has_negation,
                }) => {
                    let number = if *has_negation { -number } else { *number };

                    state.push_fmt(format_args!("{number}"));
                }
                _ => self.emit(state, value, EmitFlags::default())?,
            }
        }

        state.push_punct(Punct::RBrace);

        Ok(())
    }

    fn push_template_text(state: &mut EmitState<'_>, text: &str, plus: &str) {
        let source_text = text.replace(QUOTE, ESCAPED_QUOTE);

        for (index, line) in source_text.split('\n').enumerate() {
            if index > 0 {
                state.push(plus);
                state.push(LINE_BREAK_CHARACTER);
                state.push(plus);
            }

            state.write_quoted_text(line.strip_suffix('\r').unwrap_or(line));
        }
    }
}

impl<E: Emitter> EmitFeatures for E {}
