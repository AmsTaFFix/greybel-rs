mod directives;
mod expressions;
mod features;
mod functions;
mod statements;

use greybel_core::syntax::greybel::{Include, Inject, Switch};
use greybel_core::syntax::{
    Assignment, Call, CallStatement, ComparisonGroup, ElseClause, For, Function, Identifier, If,
    IfClause, Isa, List, ListItem, Literal, Map, MapEntry, Member, Parenthesis, Slice, While,
};
use greybel_core::{IfClauseKind, NodeId, NodeKind};
use greybel_documents::OnceSite;
use greybel_symbols::contextual_keywords::{SWITCH, TYPE};
use greybel_symbols::delimiters::{
    LINE_COMMENT, MAP_KEY_SEPARATOR, QUOTE, SLICE_SEPARATOR, STATEMENT_SEPARATOR,
};
use greybel_symbols::literals::NULL;
use greybel_symbols::{Keyword, Punct};

pub(crate) use self::directives::DirectiveEmitter;
pub(crate) use self::expressions::EmitExpressions;
pub(crate) use self::features::EmitFeatures;
pub(crate) use self::functions::EmitFunctions;
pub(crate) use self::statements::EmitStatements;
use super::{EmitFlags, EmitOutput, EmitState, LiteralStyle};
use crate::bundle::{REQUIRE, multiline_string_helper};
use crate::error::Result;

pub trait Emitter: Sized {
    const ARGUMENT_SEPARATOR: &'static str = Punct::Comma.as_str();
    const INFIX_PADDING: &'static str = "";
    const RETAINS_COMMENTS: bool = false;

    fn finish(&self, output: EmitOutput) -> String {
        output.into_code()
    }

    fn preamble(&self, _state: &EmitState<'_>) -> Vec<String> {
        Vec::new()
    }

    fn runtime_name<'a>(&'a self, name: &'a str) -> &'a str {
        name
    }

    /// Maps the first output line of a node to its first source line, and a line the node ends on without an
    /// origin of its own, such as `end if`, to its last source line.
    fn emit(&mut self, state: &mut EmitState<'_>, id: NodeId, flags: EmitFlags) -> Result<()> {
        let is_mapped = !matches!(state.kind(id), NodeKind::Chunk(_) | NodeKind::Include(_));

        if is_mapped {
            state.mark(id);
        }

        self.emit_node(state, id, flags)?;

        if is_mapped {
            state.mark_end(id);
        }

        Ok(())
    }

    fn emit_node(&mut self, state: &mut EmitState<'_>, id: NodeId, flags: EmitFlags) -> Result<()> {
        if !state.options().dev_mode && self.emit_expansions(state, id, flags)? {
            return Ok(());
        }

        if Self::is_value_expression(state, id) {
            return self.emit_value_expression(state, id);
        }

        if let Some(member) = state.class_member(id) {
            return self.emit_class_member(state, member);
        }

        match state.kind(id) {
            NodeKind::Chunk(chunk) => self.emit_body(state, state.ast().list(chunk.body)),
            NodeKind::Function(node) if node.arrow.is_some() && state.options().dev_mode => {
                self.emit_arrow(state, node, flags)
            }
            NodeKind::Function(node) => self.emit_function(state, id, node, flags),
            NodeKind::Assignment(node) => self.emit_assignment(state, id, node, flags),
            NodeKind::CallStatement(node) => self.emit_call_statement(state, node, flags),
            NodeKind::Return(_) if state.is_self_return(id) => {
                state.push_keyword(Keyword::Return);

                Ok(())
            }
            NodeKind::Return(node) => self.emit_return(state, node),
            NodeKind::If(node) => self.emit_if(state, id, node),
            NodeKind::IfClause(node) => self.emit_if_clause(state, id, node),
            NodeKind::ElseClause(node) => self.emit_else_clause(state, id, node),
            NodeKind::While(node) => self.emit_while(state, node),
            NodeKind::For(node) => self.emit_for(state, node),
            NodeKind::Break(_) => self.emit_keyword(state, Keyword::Break),
            NodeKind::Continue(_) => self.emit_keyword(state, Keyword::Continue),
            NodeKind::Identifier(node) => self.emit_name(state, id, node, flags),
            NodeKind::Member(node) => self.emit_member_or_constant(state, id, node),
            NodeKind::Index(node) => self.emit_index(state, node),
            NodeKind::Slice(node) => self.emit_slice(state, node),
            NodeKind::Call(node) => self.emit_call(state, id, node, flags),
            NodeKind::Literal(node) => self.emit_literal(state, id, node),
            NodeKind::Unary(node) => self.emit_unary(state, node),
            NodeKind::Binary(_) | NodeKind::Logical(_) => {
                self.emit_operation_chain(state, id, flags)
            }
            NodeKind::Isa(node) => self.emit_isa(state, node, flags),
            NodeKind::ComparisonGroup(node) => self.emit_comparison_group(state, node),
            NodeKind::Map(node) if !state.options().dev_mode && state.has_spread(node.fields) => {
                self.emit_spread_collection(state, node.fields, (Punct::LBrace, Punct::RBrace))
            }
            NodeKind::List(node) if !state.options().dev_mode && state.has_spread(node.items) => {
                self.emit_spread_collection(state, node.items, (Punct::LBracket, Punct::RBracket))
            }
            NodeKind::Spread(node) => {
                state.push_punct(Punct::Ellipsis);

                self.emit(state, node.argument, EmitFlags::default())
            }
            NodeKind::Map(node) => self.emit_map(state, id, node),
            NodeKind::MapEntry(node) => self.emit_map_entry(state, node, flags),
            NodeKind::List(node) => self.emit_list(state, id, node),
            NodeKind::ListItem(node) => self.emit_list_item(state, node, flags),
            NodeKind::Parenthesis(node) => self.emit_parenthesis(state, node, flags),
            NodeKind::Template(node) => self.emit_template(state, id, node),
            NodeKind::Enum(node) => self.emit_enum(state, id, node),
            NodeKind::Assert(node) => self.emit_assert(state, id, node),
            NodeKind::Export(_)
            | NodeKind::Switch(_)
            | NodeKind::DestructuringAssignment(_)
            | NodeKind::Class(_)
            | NodeKind::TypeStatement(_) => self.emit_statement_sugar(state, id),
            NodeKind::Ternary(_) | NodeKind::Coalesce(_) => self.emit_value_expression(state, id),
            NodeKind::TypeAssertion(node) => self.emit_type_assertion(state, node, flags),
            NodeKind::EmptyExpression(_)
            | NodeKind::UnknownExpression(_)
            | NodeKind::InvalidCodeExpression(_)
            | NodeKind::Noop(_) => Ok(()),
            NodeKind::Import(node) => self.emit_import(state, id, node),
            NodeKind::Include(node) => self.emit_include(state, id, node),
            NodeKind::Envar(node) => self.emit_envar(state, node),
            NodeKind::Inject(node) => self.emit_inject(state, id, node),
            NodeKind::Debugger(_) => {
                if !state.options().dev_mode && !state.options().retain_debugger {
                    state.push(LINE_COMMENT);
                }

                self.emit_keyword(state, Keyword::Debugger)
            }
            NodeKind::Line(_) => {
                if state.options().dev_mode {
                    state.push_keyword(Keyword::Line);
                } else {
                    let line = state.start_line(id).to_string();

                    state.push(&line);
                }

                Ok(())
            }
            NodeKind::File(node) => self.emit_file(state, node),
            NodeKind::Bitwise(node) => self.emit_bitwise(state, node),
            NodeKind::ImportCode(node) => self.emit_import_code(state, id, node),
        }
    }

    fn emit_identifier(
        &mut self,
        state: &mut EmitState<'_>,
        node: &Identifier,
        _flags: EmitFlags,
    ) -> Result<()> {
        state.push(state.resolve(node.name));

        Ok(())
    }

    fn emit_body(&mut self, state: &mut EmitState<'_>, body: &[NodeId]) -> Result<()> {
        for &item in body {
            if state.is_noop(item) || state.is_omitted(item) {
                continue;
            }

            self.emit(state, item, EmitFlags::default())?;
            self.end_statement(state);
        }

        Ok(())
    }

    fn end_statement(&mut self, state: &mut EmitState<'_>) {
        state.push_eol();
    }

    fn begin_line(&mut self, _state: &mut EmitState<'_>) {}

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

    fn emit_parameters(&mut self, state: &mut EmitState<'_>, parameters: &[NodeId]) -> Result<()> {
        let parameters = state.collect_emitted_parameters(parameters);

        self.emit_with_separators(state, &parameters, Punct::Comma.as_str())
    }

    fn emit_assignment(
        &mut self,
        state: &mut EmitState<'_>,
        _id: NodeId,
        node: &Assignment,
        _flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.variable, EmitFlags::default())?;
        state.push_punct(Punct::Assign);

        self.emit(state, node.init, EmitFlags::default())
    }

    fn emit_call_statement(
        &mut self,
        state: &mut EmitState<'_>,
        node: &CallStatement,
        _flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.expression, EmitFlags::default())
    }

    fn emit_if(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &If) -> Result<()> {
        let shorthand = state.is_shorthand(id, node.shorthand);

        if shorthand {
            for (index, &clause) in state.ast().list(node.clauses).iter().enumerate() {
                if index > 0 {
                    state.push(" ");
                }

                self.emit(state, clause, EmitFlags::default())?;
            }

            return Ok(());
        }

        for &clause in state.ast().list(node.clauses) {
            self.emit(state, clause, EmitFlags::default())?;
        }

        state.push_keyword(Keyword::EndIf);

        Ok(())
    }

    fn emit_if_clause(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &IfClause,
    ) -> Result<()> {
        state.push_keyword(match node.kind {
            IfClauseKind::If => Keyword::If,
            IfClauseKind::ElseIf => Keyword::ElseIf,
        });
        state.push(" ");
        self.emit(state, node.condition, EmitFlags::default())?;
        if state.is_shorthand(id, node.shorthand) {
            state.push(" ");
            state.push_keyword(Keyword::Then);
            state.push(" ");

            return self.emit_first(state, state.ast().list(node.body));
        }

        state.push(" ");
        state.push_keyword(Keyword::Then);
        state.push_eol();

        self.emit_body(state, state.ast().list(node.body))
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

        state.push_keyword(Keyword::Else);
        state.push_eol();

        self.emit_body(state, state.ast().list(node.body))
    }

    fn emit_while(&mut self, state: &mut EmitState<'_>, node: &While) -> Result<()> {
        state.push_keyword(Keyword::While);
        state.push(" ");
        self.emit(state, node.condition, EmitFlags::default())?;
        state.push_eol();
        self.emit_body(state, state.ast().list(node.body))?;
        state.push_keyword(Keyword::EndWhile);

        Ok(())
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
            self.emit(state, node.sequence, EmitFlags::default())?;
            state.push_eol();
            self.emit_body(state, &state.ast().list(node.body)[header.prelude..])?;
            state.push_keyword(Keyword::EndFor);

            return Ok(());
        }

        let variable_flags = EmitFlags {
            is_for_loop_variable: true,
            ..EmitFlags::default()
        };

        self.emit(state, node.variable, variable_flags)?;
        state.push(" ");
        state.push_keyword(Keyword::In);
        state.push(" ");
        self.emit(state, node.sequence, EmitFlags::default())?;
        state.push_eol();
        self.emit_body(state, state.ast().list(node.body))?;
        state.push_keyword(Keyword::EndFor);

        Ok(())
    }

    fn emit_member(&mut self, state: &mut EmitState<'_>, node: &Member) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;
        state.push_punct(Punct::Dot);

        let identifier_flags = EmitFlags {
            is_member: true,
            ..EmitFlags::default()
        };

        self.emit(state, node.identifier, identifier_flags)
    }

    fn emit_slice(&mut self, state: &mut EmitState<'_>, node: &Slice) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;
        state.push_punct(Punct::LBracket);
        self.emit(state, node.left, EmitFlags::default())?;
        state.push(SLICE_SEPARATOR);
        self.emit(state, node.right, EmitFlags::default())?;
        state.push_punct(Punct::RBracket);

        Ok(())
    }

    fn emit_call(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Call,
        _flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.base, EmitFlags::default())?;

        self.emit_call_arguments(state, id, node)
    }

    fn emit_literal(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Literal,
    ) -> Result<()> {
        state.push_literal(
            id,
            node,
            state.text(id),
            LiteralStyle::Output,
            self.runtime_name(multiline_string_helper(state.options())),
        );

        Ok(())
    }

    fn emit_operation_chain(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        flags: EmitFlags,
    ) -> Result<()> {
        let ast = state.ast();
        let mut links = vec![(id, flags)];
        let mut operand_flags = self.enter_operation(state, id, flags);
        let mut operand = ast.kind(id).chain_left().unwrap_or(id);

        while let Some(left) = ast.kind(operand).chain_left()
            && !Self::emits_expansion(state, operand)
        {
            state.mark(operand);
            links.push((operand, operand_flags));
            operand_flags = self.enter_operation(state, operand, operand_flags);
            operand = left;
        }

        self.emit(state, operand, operand_flags)?;

        for &(link, flags) in links.iter().rev() {
            self.finish_operation(state, link, flags)?;
        }

        Ok(())
    }

    fn emits_expansion(state: &EmitState<'_>, id: NodeId) -> bool {
        let expansions = &state.ast().expansions;

        !state.options().dev_mode
            && (expansions.instead(id).is_some()
                || expansions.value(id).is_some()
                || expansions.before(id).is_some())
    }

    fn enter_operation(
        &mut self,
        _state: &mut EmitState<'_>,
        _id: NodeId,
        _flags: EmitFlags,
    ) -> EmitFlags {
        EmitFlags::default()
    }

    fn finish_operation(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        _flags: EmitFlags,
    ) -> Result<()> {
        match state.kind(id) {
            NodeKind::Binary(node) => {
                state.push(node.operator.as_str());

                self.emit(state, node.right, EmitFlags::default())
            }
            NodeKind::Logical(node) => {
                state.push(" ");
                state.push(node.operator.as_str());
                state.push(" ");

                self.emit(state, node.right, EmitFlags::default())
            }
            _ => Ok(()),
        }
    }

    fn emit_isa(&mut self, state: &mut EmitState<'_>, node: &Isa, _flags: EmitFlags) -> Result<()> {
        self.emit(state, node.left, EmitFlags::default())?;
        state.push(" ");
        state.push_keyword(Keyword::Isa);
        state.push(" ");

        self.emit(state, node.right, EmitFlags::default())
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
            state.push(operator.as_str());
            self.emit(state, expression, EmitFlags::default())?;
        }

        Ok(())
    }

    fn emit_map(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Map) -> Result<()> {
        state.push_punct(Punct::LBrace);

        let deferred_functions = self.emit_items(
            state,
            id,
            state.ast().list(node.fields),
            Punct::Comma.as_str(),
        )?;

        state.push_punct(Punct::RBrace);

        self.emit_deferred_functions(state, &deferred_functions)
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

        self.emit(state, node.value, flags)
    }

    fn emit_list(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &List) -> Result<()> {
        state.push_punct(Punct::LBracket);

        let deferred_functions = self.emit_items(
            state,
            id,
            state.ast().list(node.items),
            Punct::Comma.as_str(),
        )?;

        state.push_punct(Punct::RBracket);

        self.emit_deferred_functions(state, &deferred_functions)
    }

    fn emit_list_item(
        &mut self,
        state: &mut EmitState<'_>,
        node: &ListItem,
        flags: EmitFlags,
    ) -> Result<()> {
        self.emit(state, node.value, flags)
    }

    fn emit_block_body(
        &mut self,
        state: &mut EmitState<'_>,
        body: &[NodeId],
        end: Keyword,
    ) -> Result<()> {
        state.push_eol();
        self.emit_body(state, body)?;
        state.push_keyword(end);

        Ok(())
    }

    fn separate_statements(&mut self, state: &mut EmitState<'_>) {
        state.push_eol();
    }

    fn emit_switch(&mut self, state: &mut EmitState<'_>, node: &Switch) -> Result<()> {
        state.push(SWITCH);
        state.push(" ");
        self.emit(state, node.subject, EmitFlags::default())?;
        state.push_eol();

        for case in &node.cases {
            self.emit_switch_case(state, case)?;
            state.push_eol();
            self.emit_body(state, state.ast().list(case.body))?;
        }

        if let Some(fallback) = node.fallback {
            state.push_keyword(Keyword::Else);
            state.push_eol();
            self.emit_body(state, state.ast().list(fallback))?;
        }

        state.push_keyword(Keyword::EndSwitch);

        Ok(())
    }

    fn emit_arrow_body(&mut self, state: &mut EmitState<'_>, node: &Function) -> Result<()> {
        state.push_eol();
        self.emit_function_body(state, node)?;
        state.push_keyword(Keyword::EndFunction);

        Ok(())
    }

    fn emit_block_source(&mut self, state: &mut EmitState<'_>, id: NodeId) {
        let text = state.text(id).to_owned();

        state.push(&text);
    }

    fn emit_parenthesis(
        &mut self,
        state: &mut EmitState<'_>,
        node: &Parenthesis,
        _flags: EmitFlags,
    ) -> Result<()> {
        state.push_punct(Punct::LParen);
        self.emit(state, node.expression, EmitFlags::default())?;
        state.push_punct(Punct::RParen);

        Ok(())
    }

    fn emit_inject(&mut self, state: &mut EmitState<'_>, id: NodeId, node: &Inject) -> Result<()> {
        if state.options().dev_mode {
            {
                let text = state.read(node.path);

                state.push_keyword(Keyword::Inject);
                state.push(" ");
                state.write_quoted_text(&text);
            };

            return Ok(());
        }

        let Some(module) = state.module() else {
            {
                let text = state.read(node.path);

                state.push_keyword(Keyword::Inject);
                state.push(" ");
                state.write_quoted_text(&text);
                state.push(STATEMENT_SEPARATOR);
            };

            return Ok(());
        };

        match module.injection(id) {
            Some(content) => state.push_injection(
                id,
                content,
                self.runtime_name(multiline_string_helper(state.options())),
            ),
            None => state.push(NULL),
        }

        Ok(())
    }

    fn require_assignment(&self, _state: &EmitState<'_>, namespace: &str) -> String {
        format!(
            " {} {REQUIRE}{}{QUOTE}{namespace}{QUOTE}{}",
            Punct::Assign,
            Punct::LParen,
            Punct::RParen
        )
    }

    fn emit_include(
        &mut self,
        state: &mut EmitState<'_>,
        id: NodeId,
        node: &Include,
    ) -> Result<()> {
        let has_comment_prefix = Self::RETAINS_COMMENTS && node.has_comment_prefix;

        if state.options().dev_mode {
            let text = state.read(node.path);

            state.push_keyword(if has_comment_prefix {
                node.keyword()
            } else if node.is_once {
                Keyword::IncludeOnce
            } else {
                Keyword::Include
            });
            state.push(" ");
            if node.type_only {
                state.push(TYPE);
                state.push(" ");
            }

            state.write_quoted_text(&text);
            if !has_comment_prefix {
                state.push(STATEMENT_SEPARATOR);
            }

            return Ok(());
        }

        if node.type_only {
            return Ok(());
        }

        if let Some(OnceSite::Run(_)) = state.once_site(id) {
            let files = state.take_once_files(id);

            return self.emit_once_files(state, &files);
        }

        let Some(dependency) = state.dependency_module(id) else {
            {
                let text = state.read(node.path);

                state.push_keyword(if node.is_once {
                    Keyword::IncludeOnce
                } else {
                    Keyword::Include
                });
                state.push(" ");
                state.write_quoted_text(&text);
                state.push(STATEMENT_SEPARATOR);
            };

            return Ok(());
        };

        state.with_module(dependency, |state| {
            let root = state.ast().root();

            self.emit(state, root, EmitFlags::default())
        })
    }
}
