use crate::ast::{AstNode, DumpContext, NodeFieldContainer, NodeId};
use crate::diagnostics::KeywordDiagnostic;
use crate::error::ParseResult;
use crate::lexer::Keyword;
use crate::parser::{KeywordStatement, Parser};

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct Break {
    pub loop_node: Option<NodeId>,
}

impl AstNode for Break {
    fn type_name(&self) -> &'static str {
        "BreakStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let type_name = self.type_name();

        format!("{type_name}[{}]", ctx.location())
    }
}

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct Continue {
    pub loop_node: Option<NodeId>,
}

impl AstNode for Continue {
    fn type_name(&self) -> &'static str {
        "ContinueStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let type_name = self.type_name();

        format!("{type_name}[{}]", ctx.location())
    }
}

impl Break {
    pub fn parse(parser: &mut Parser<'_>) -> ParseResult<NodeId> {
        let loop_node = LoopJumpRule::resolve_loop(parser, Keyword::Break)?;
        let span = parser.prev().span();

        Ok(parser.alloc(Break { loop_node }, span))
    }
}

impl Continue {
    pub fn parse(parser: &mut Parser<'_>) -> ParseResult<NodeId> {
        let loop_node = LoopJumpRule::resolve_loop(parser, Keyword::Continue)?;
        let span = parser.prev().span();

        Ok(parser.alloc(Continue { loop_node }, span))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LoopJumpRule;

impl KeywordStatement for LoopJumpRule {
    fn keywords(&self) -> &[Keyword] {
        &[Keyword::Break, Keyword::Continue]
    }

    fn parse(&self, parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<()> {
        let depth = parser.stream.blocks.depth();
        let item = Self::parse_jump(parser, keyword)?;

        parser.emit_statement(depth, item, true);

        Ok(())
    }

    fn parse_shorthand(
        &self,
        parser: &mut Parser<'_>,
        keyword: Keyword,
    ) -> ParseResult<Option<NodeId>> {
        Self::parse_jump(parser, keyword).map(Some)
    }
}

impl LoopJumpRule {
    fn resolve_loop(parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<Option<NodeId>> {
        let loop_node = parser.stream.scopes.innermost_loop();

        if loop_node.is_none() {
            let span = parser.prev().span();
            let diagnostic =
                if keyword == Keyword::Break && parser.grammar().reports_break_as_unmatched_block {
                    KeywordDiagnostic::UnmatchedBreak
                } else {
                    KeywordDiagnostic::JumpOutsideLoop(keyword)
                };

            parser.report_at(diagnostic, span)?;
        }

        Ok(loop_node)
    }

    fn parse_jump(parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<NodeId> {
        parser.advance()?;

        if keyword == Keyword::Break {
            Break::parse(parser)
        } else {
            Continue::parse(parser)
        }
    }
}
