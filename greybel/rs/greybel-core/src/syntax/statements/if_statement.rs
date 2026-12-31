use crate::ast::{AstNode, DumpContext, NodeFieldContainer, NodeId, NodeKind, NodeList, NodeStore};
use crate::diagnostics::{BlockDiagnostic, ExpectationDiagnostic, KeywordDiagnostic};
use crate::error::ParseResult;
use crate::lexer::{KEYWORDS, Keyword, Punct, TokenKind};
use crate::parser::{Expectation, KeywordStatement, Parser, PendingBlock, groups};
use crate::position::Span;
use crate::syntax::EmptyExpression;

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct If {
    pub shorthand: bool,
    #[child]
    pub clauses: NodeList,
}

impl AstNode for If {
    fn type_name(&self) -> &'static str {
        if self.shorthand {
            "IfShorthandStatement"
        } else {
            "IfStatement"
        }
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let loc = ctx.location();

        if self.clauses.is_empty() {
            format!("IfStatement[{loc}][]")
        } else {
            format!("IfStatement[{loc}][\n{}\n]", ctx.block(self.clauses))
        }
    }
}

impl If {
    fn is_discardable_keyword_or_literal(parser: &Parser<'_>) -> bool {
        match parser.token().kind() {
            TokenKind::BooleanLiteral | TokenKind::NilLiteral => true,
            TokenKind::Keyword => parser
                .token()
                .keyword()
                .is_some_and(|k| KEYWORDS.contains(&k)),
            _ => false,
        }
    }

    fn parse_condition(parser: &mut Parser<'_>) -> ParseResult<(NodeId, Span)> {
        let start = parser.prev().span();
        let condition = parser.parse_expr(None)?;

        parser.register_line_item(condition);
        Self::require_then(parser, start)?;

        Ok((condition, start))
    }

    fn require_then(parser: &mut Parser<'_>, start: Span) -> ParseResult<bool> {
        if parser.grammar().has_shorthand_if_hints && parser.token().is_punct(Punct::Assign) {
            let span = parser.token().span();

            parser.raise_at(KeywordDiagnostic::AssignmentInCondition, span)?;
        }

        parser.require(Expectation::Keyword(Keyword::Then), Some(start.start))
    }

    pub(crate) fn parse_shorthand(
        parser: &mut Parser<'_>,
        condition: NodeId,
        start: Span,
    ) -> ParseResult<()> {
        let depth = parser.stream.blocks.depth();
        let (node, mut has_line_continuation) =
            Self::parse_shorthand_clauses(parser, condition, start)?;

        parser.emit_statement(depth, node, true);
        if !parser.grammar().shorthand_else_if && parser.token().is_keyword(Keyword::ElseIf) {
            let span = parser.token().span();

            parser.report_at(KeywordDiagnostic::ElseIfInShorthandIf, span)?;

            while !parser.is_at_any(groups::STATEMENT_END) {
                parser.advance()?;
            }
        }

        if !has_line_continuation && Self::is_discardable_keyword_or_literal(parser) {
            parser.advance()?;
            has_line_continuation = true;
        }

        parser.stream.has_line_continuation = has_line_continuation;

        Ok(())
    }

    fn parse_shorthand_clauses(
        parser: &mut Parser<'_>,
        condition: NodeId,
        start: Span,
    ) -> ParseResult<(NodeId, bool)> {
        let node = parser.alloc(
            If {
                shorthand: true,
                clauses: NodeList::EMPTY,
            },
            start.open(),
        );

        let depth = parser.stream.blocks.depth();
        let item = parser.parse_shorthand_statement()?;

        if !parser.grammar().functions_in_shorthand_if && parser.stream.blocks.depth() > depth {
            let span = parser.token().span();

            parser.raise_at(
                BlockDiagnostic::UnmatchedEnd {
                    end: Keyword::EndIf.as_str().to_owned(),
                    block: Keyword::If.as_str(),
                },
                span,
            )?;
        }

        let body = parser.stream.nodes.push_list(&[item]);
        let first = parser.alloc(
            IfClause {
                kind: IfClauseKind::If,
                shorthand: true,
                condition,
                body,
            },
            start.extend_to(&parser.token().span()),
        );
        let mut clauses = parser.stream.nodes.take_list_buffer();

        clauses.push(first);

        while parser.grammar().shorthand_else_if && parser.token().is_keyword(Keyword::ElseIf) {
            parser.advance()?;

            let (condition, clause_start) = Self::parse_condition(parser)?;
            let item = parser.parse_shorthand_statement()?;
            let body = parser.stream.nodes.push_list(&[item]);

            clauses.push(parser.alloc(
                IfClause {
                    kind: IfClauseKind::ElseIf,
                    shorthand: true,
                    condition,
                    body,
                },
                clause_start.extend_to(&parser.token().span()),
            ));
        }

        let mut has_line_continuation = false;

        if parser.token().is_keyword(Keyword::Else) {
            parser.advance()?;

            let else_start = parser.token().span();
            let item = parser.parse_shorthand_statement()?;
            let body = parser.stream.nodes.push_list(&[item]);

            clauses.push(parser.alloc(
                ElseClause {
                    shorthand: true,
                    body,
                },
                else_start.extend_to(&parser.token().span()),
            ));
            has_line_continuation = true;
        }

        let end = parser.token().span();
        let clauses = parser.stream.nodes.finish_list(clauses);

        parser.stream.nodes.close(node, &end);
        parser.stream.nodes.set_kind(
            node,
            If {
                shorthand: true,
                clauses,
            },
        );

        Ok((node, has_line_continuation))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IfClauseKind {
    If,
    ElseIf,
}

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct IfClause {
    pub kind: IfClauseKind,
    pub shorthand: bool,
    #[child]
    pub condition: NodeId,
    #[child]
    #[body]
    pub body: NodeList,
}

impl AstNode for IfClause {
    fn type_name(&self) -> &'static str {
        match (self.kind, self.shorthand) {
            (IfClauseKind::If, false) => "IfClause",
            (IfClauseKind::If, true) => "IfShorthandClause",
            (IfClauseKind::ElseIf, false) => "ElseifClause",
            (IfClauseKind::ElseIf, true) => "ElseifShorthandClause",
        }
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let name = self.type_name();
        let loc = ctx.location();
        let condition = ctx.child(self.condition);

        if self.body.is_empty() {
            format!("{name}[{loc}][{condition}]")
        } else {
            format!("{name}[{loc}][{condition}\n{}\n]", ctx.block(self.body))
        }
    }
}

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct ElseClause {
    pub shorthand: bool,
    #[child]
    #[body]
    pub body: NodeList,
}

impl AstNode for ElseClause {
    fn type_name(&self) -> &'static str {
        if self.shorthand {
            "ElseShorthandClause"
        } else {
            "ElseClause"
        }
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let name = self.type_name();

        if self.body.is_empty() {
            format!("{name}[]")
        } else {
            format!("{name}[{}][\n{}\n}}]", ctx.location(), ctx.block(self.body))
        }
    }
}

pub struct OpenIf {
    pub node: NodeId,
    pub clause: NodeId,
    pub body: Vec<NodeId>,
    pub clauses: Vec<NodeId>,
}

impl OpenIf {
    fn advance_clause(parser: &mut Parser<'_>, next_kind: NextClause) -> ParseResult<()> {
        let buffer = parser.stream.nodes.take_list_buffer();
        let Some(block) = parser.stream.blocks.top_mut_as::<OpenIf>() else {
            return match next_kind {
                NextClause::End => {
                    parser.raise_unmatched_end(Keyword::EndIf.as_str(), Keyword::If.as_str())
                }
                NextClause::Else | NextClause::ElseIf => {
                    parser.raise_missing_starter(Keyword::Else.as_str())
                }
            };
        };
        let (node, clause) = (block.node, block.clause);
        let body = std::mem::replace(&mut block.body, buffer);

        block.clauses.push(clause);

        let end = parser.prev().span();

        parser.stream.nodes.close_block(clause, body, &end);

        let new_clause = match next_kind {
            NextClause::ElseIf => {
                let start = parser.token().span();
                let condition = parser.parse_expr(None)?;

                If::require_then(parser, start)?;

                parser.alloc(
                    IfClause {
                        kind: IfClauseKind::ElseIf,
                        shorthand: false,
                        condition,
                        body: NodeList::EMPTY,
                    },
                    start.open(),
                )
            }
            NextClause::Else => {
                let start = parser.prev().span();

                parser.alloc(
                    ElseClause {
                        shorthand: false,
                        body: NodeList::EMPTY,
                    },
                    start.open(),
                )
            }
            NextClause::End => {
                parser.complete_top_block(&end);
                parser.stream.blocks.push_statement(node);

                return Ok(());
            }
        };

        if let Some(block) = parser.stream.blocks.top_mut_as::<OpenIf>() {
            block.clause = new_clause;
        }

        Ok(())
    }
}

impl PendingBlock for OpenIf {
    fn body_mut(&mut self) -> &mut Vec<NodeId> {
        &mut self.body
    }

    fn name(&self) -> &'static str {
        Keyword::If.as_str()
    }

    fn requires_end_keyword(&self, nodes: &NodeStore) -> bool {
        matches!(nodes.get(self.clause).kind, NodeKind::ElseClause(_))
    }

    fn start(&self, nodes: &NodeStore) -> u32 {
        nodes.get(self.node).span.start
    }

    fn complete(self: Box<Self>, parser: &mut Parser<'_>, end: &Span) {
        let Self {
            node,
            clause,
            body,
            mut clauses,
        } = *self;
        let nodes = &mut parser.stream.nodes;

        if !body.is_empty() {
            nodes.close_block(clause, body, end);
            clauses.push(clause);
        }

        let clauses = nodes.finish_list(clauses);

        if let NodeKind::If(node) = &mut nodes.get_mut(node).kind {
            node.clauses = clauses;
        }

        nodes.close(node, end);
        parser.register_line_item(node);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NextClause {
    ElseIf,
    Else,
    End,
}

#[derive(Debug, Clone, Copy)]
pub struct IfRule;

impl KeywordStatement for IfRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::If]
    }

    fn parse(&self, parser: &mut Parser<'_>, _keyword: Keyword) -> ParseResult<()> {
        parser.advance()?;

        let (condition, start) = If::parse_condition(parser)?;

        if !parser.is_at_any(groups::BLOCK_END_OF_LINE) {
            return If::parse_shorthand(parser, condition, start);
        }

        let node = parser.alloc(
            If {
                shorthand: false,
                clauses: NodeList::EMPTY,
            },
            start.open(),
        );
        let clause = parser.alloc(
            IfClause {
                kind: IfClauseKind::If,
                shorthand: false,
                condition,
                body: NodeList::EMPTY,
            },
            start.extend_to(&parser.token().span()),
        );

        parser.attach_pending_comments(node);
        parser.set_last_statement(clause);

        let (body, clauses) = (
            parser.stream.nodes.take_list_buffer(),
            parser.stream.nodes.take_list_buffer(),
        );

        parser.stream.blocks.push(OpenIf {
            node,
            clause,
            body,
            clauses,
        });

        Ok(())
    }

    fn parse_shorthand(
        &self,
        parser: &mut Parser<'_>,
        _keyword: Keyword,
    ) -> ParseResult<Option<NodeId>> {
        parser.advance()?;

        let (condition, start) = If::parse_condition(parser)?;

        If::parse_shorthand_clauses(parser, condition, start).map(|(node, _)| Some(node))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ElseRule;

impl KeywordStatement for ElseRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::ElseIf, Keyword::Else]
    }

    fn parse(&self, parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<()> {
        parser.advance()?;
        parser.flush_pending_comments();

        let next_kind = if keyword == Keyword::ElseIf {
            NextClause::ElseIf
        } else {
            NextClause::Else
        };

        OpenIf::advance_clause(parser, next_kind)?;
        if let Some(clause) = parser
            .stream
            .blocks
            .top_mut_as::<OpenIf>()
            .map(|block| block.clause)
        {
            parser.consume_inline_comment(clause)?;
        }

        Ok(())
    }

    fn parse_shorthand(
        &self,
        parser: &mut Parser<'_>,
        keyword: Keyword,
    ) -> ParseResult<Option<NodeId>> {
        if keyword != Keyword::Else {
            return Ok(None);
        }

        let span = parser.token().span();

        parser.advance()?;
        if !parser.is_at_any(groups::STATEMENT_END) {
            let diagnostic = ExpectationDiagnostic::OneOf {
                actual: parser.token().describe(parser.source()),
                expectations: vec![
                    Expectation::Keyword(Keyword::Else).describe(),
                    Expectation::Eol.describe(),
                ],
            };
            let span = parser.token().span();

            parser.raise_at(diagnostic, span)?;

            return parser.parse_invalid_code().map(Some);
        }

        Ok(Some(parser.alloc(EmptyExpression, span)))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EndIfRule;

impl KeywordStatement for EndIfRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::EndIf]
    }

    fn parse(&self, parser: &mut Parser<'_>, _keyword: Keyword) -> ParseResult<()> {
        parser.parse_block_end(|parser| OpenIf::advance_clause(parser, NextClause::End))
    }
}
