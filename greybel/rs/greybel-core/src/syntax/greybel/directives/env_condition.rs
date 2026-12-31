use greybel_symbols::literals::FALSE;

use crate::ast::EnvConditionSite;
use crate::diagnostics::BlockDiagnostic;
use crate::parser::{ChunkData, KeywordStatement, PendingBlock};
use crate::{Keyword, NodeId, NodeStore, ParseResult, Parser, Span};

pub struct EnvCondition {
    is_truthy: bool,
    start: Span,
    name: String,
    name_span: Span,
    else_span: Option<Span>,
    in_else: bool,
    if_body: Vec<NodeId>,
    else_body: Vec<NodeId>,
    if_chunk_data: Option<ChunkData>,
    else_chunk_data: Option<ChunkData>,
}

impl EnvCondition {
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        self.is_truthy
    }

    fn is_truthy_value(value: Option<&String>) -> bool {
        value.is_some_and(|v| !v.is_empty() && !FALSE_VALUES.contains(&v.as_str()))
    }

    fn raise_unmatched_end(parser: &mut Parser<'_>, directive: Keyword) -> ParseResult<()> {
        let span = parser.prev().span();
        let diagnostic = BlockDiagnostic::UnmatchedEnd {
            end: directive.as_str().to_owned(),
            block: Keyword::IfEnv.as_str(),
        };

        parser.raise_at(diagnostic, span)
    }

    /// The directive's site: an active `#ifenv` excludes its `#elseenv` branch, an inactive one its own.
    fn create_site(&self, end_span: Span) -> EnvConditionSite {
        let inactive_span = if self.is_truthy {
            self.else_span.map(|else_span| Span {
                start: else_span.end,
                end: end_span.start,
            })
        } else {
            Some(Span {
                start: self.name_span.end,
                end: self
                    .else_span
                    .map_or(end_span.start, |else_span| else_span.start),
            })
        };

        EnvConditionSite {
            name: self.name.clone(),
            name_span: self.name_span,
            is_truthy: self.is_truthy,
            inactive_span,
        }
    }

    fn active_chunk_data(&mut self) -> &mut Option<ChunkData> {
        if self.in_else {
            &mut self.else_chunk_data
        } else {
            &mut self.if_chunk_data
        }
    }
}

impl PendingBlock for EnvCondition {
    fn body_mut(&mut self) -> &mut Vec<NodeId> {
        if self.in_else {
            &mut self.else_body
        } else {
            &mut self.if_body
        }
    }

    fn name(&self) -> &'static str {
        Keyword::IfEnv.as_str()
    }

    fn start(&self, _nodes: &NodeStore) -> u32 {
        self.start.start
    }

    fn complete(self: Box<Self>, parser: &mut Parser<'_>, _end: &Span) {
        parser.stream.chunk_data_mut().pop();
    }
}

const FALSE_VALUES: [&str; 2] = ["0", FALSE];

#[derive(Debug, Clone, Copy)]
pub struct IfEnvRule;

impl KeywordStatement for IfEnvRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::IfEnv]
    }

    fn parse(&self, parser: &mut Parser<'_>, _keyword: Keyword) -> ParseResult<()> {
        let start = parser.token().span();

        parser.advance()?;

        let key = parser.token().value(parser.source()).into_owned();
        let name_span = parser.token().span();

        parser.advance()?;

        let condition = EnvCondition {
            is_truthy: EnvCondition::is_truthy_value(parser.options().environment.get(&key)),
            start,
            name: key,
            name_span,
            else_span: None,
            in_else: false,
            if_body: Vec::new(),
            else_body: Vec::new(),
            if_chunk_data: None,
            else_chunk_data: None,
        };

        parser.stream.blocks_mut().push(condition);
        parser.stream.chunk_data_mut().push(ChunkData::default());

        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ElseEnvRule;

impl KeywordStatement for ElseEnvRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::ElseEnv]
    }

    fn parse(&self, parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<()> {
        let else_span = parser.token().span();

        parser.advance()?;
        if !parser.stream.blocks().is_top::<EnvCondition>() {
            return EnvCondition::raise_unmatched_end(parser, keyword);
        }

        let state = parser.stream.chunk_data_mut().pop();
        let condition = parser
            .stream
            .blocks_mut()
            .top_mut_as::<EnvCondition>()
            .expect("checked above");

        *condition.active_chunk_data() = state;
        condition.in_else = true;
        condition.else_span = Some(else_span);

        let next_state = condition.active_chunk_data().take().unwrap_or_default();

        parser.stream.chunk_data_mut().push(next_state);

        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EndIfEnvRule;

impl KeywordStatement for EndIfEnvRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::EndIfEnv]
    }

    fn parse(&self, parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<()> {
        let end_span = parser.token().span();

        parser.advance()?;

        let Some(mut condition) = parser.stream.blocks_mut().pop_as::<EnvCondition>() else {
            return EnvCondition::raise_unmatched_end(parser, keyword);
        };

        *condition.active_chunk_data() = parser.stream.chunk_data_mut().pop();

        let site = condition.create_site(end_span);
        let (body, state) = if condition.is_truthy {
            (condition.if_body, condition.if_chunk_data)
        } else {
            (condition.else_body, condition.else_chunk_data)
        };

        parser.stream.blocks_mut().top_mut().body_mut().extend(body);
        if let Some(state) = state {
            parser.stream.chunk_data_mut().current_mut().merge(state);
        }

        parser
            .stream
            .chunk_data_mut()
            .current_mut()
            .env_conditions
            .push(site);

        Ok(())
    }
}
