use crate::ast::NodeId;
use crate::error::ParseResult;
use crate::lexer::Keyword;
use crate::parser::Parser;

pub trait KeywordStatement: Sync {
    fn keywords(&self) -> &[Keyword];
    fn parse(&self, parser: &mut Parser<'_>, keyword: Keyword) -> ParseResult<()>;

    /// Returns `None` without consuming a token if the statement isn't allowed in a shorthand body.
    fn parse_shorthand(
        &self,
        _parser: &mut Parser<'_>,
        _keyword: Keyword,
    ) -> ParseResult<Option<NodeId>> {
        Ok(None)
    }
}
