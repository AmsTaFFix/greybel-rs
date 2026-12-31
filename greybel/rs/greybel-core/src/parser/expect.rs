use super::Parser;
use crate::diagnostics::ExpectationDiagnostic;
use crate::error::ParseResult;
use crate::lexer::{
    AnyToken, Comment, Eof, Eol, Keyword, KeywordToken, Punct, Punctuator, SliceOperator, TokenKind,
};
use crate::position::Span;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Expectation {
    Punct(Punct),
    Keyword(Keyword),
    Eol,
    Eof,
    SliceOperator,
    Comment,
}

impl Expectation {
    #[must_use]
    pub fn matches(self, token: &AnyToken) -> bool {
        match self {
            Expectation::Punct(punct) => token.is_punct(punct),
            Expectation::Keyword(k) => token.is_keyword(k),
            Expectation::Eol => token.is_eol(),
            Expectation::Eof => token.is_eof(),
            Expectation::SliceOperator => token.kind() == TokenKind::SliceOperator,
            Expectation::Comment => token.is_comment(),
        }
    }

    #[must_use]
    pub fn matches_any(group: &[Expectation], token: &AnyToken) -> bool {
        group.iter().any(|e| e.matches(token))
    }

    #[must_use]
    pub fn describe(self) -> String {
        match self {
            Expectation::Punct(punct) => Punctuator::describe_punct(punct),
            Expectation::Keyword(k) => KeywordToken::describe_keyword(k),
            Expectation::Eol => Eol::DESCRIPTION.into(),
            Expectation::Eof => Eof::DESCRIPTION.into(),
            Expectation::SliceOperator => SliceOperator::DESCRIPTION.into(),
            Expectation::Comment => Comment::DESCRIPTION.into(),
        }
    }
}

pub mod groups {
    use super::Expectation;
    use crate::lexer::Punct;

    pub const BLOCK_END_OF_LINE: &[Expectation] = &[Expectation::Eol, Expectation::Comment];
    pub const STATEMENT_END: &[Expectation] =
        &[Expectation::Eol, Expectation::Eof, Expectation::Comment];
    pub const ASSIGNMENT_END_OF_EXPR: &[Expectation] =
        &[Expectation::Eof, Expectation::Eol, Expectation::Comment];
    pub const COMMAND_ARGUMENTS_END: &[Expectation] = &[
        Expectation::Punct(Punct::Comma),
        Expectation::Eol,
        Expectation::Eof,
    ];
    pub const RETURN_END: &[Expectation] =
        &[Expectation::Eol, Expectation::Eof, Expectation::Comment];
    pub const PARAMETERS_END: &[Expectation] = &[
        Expectation::Punct(Punct::RParen),
        Expectation::Eof,
        Expectation::Eol,
    ];
    pub const CALL_ARGUMENTS_END: &[Expectation] = &[
        Expectation::Punct(Punct::Comma),
        Expectation::Punct(Punct::RParen),
    ];
    pub const MAP_SEPARATOR: &[Expectation] = &[
        Expectation::Punct(Punct::Comma),
        Expectation::Punct(Punct::RBrace),
    ];
    pub const LIST_SEPARATOR: &[Expectation] = &[
        Expectation::Punct(Punct::Comma),
        Expectation::Punct(Punct::RBracket),
    ];
}

impl Parser<'_> {
    #[must_use]
    pub fn is_at_any(&self, group: &[Expectation]) -> bool {
        Expectation::matches_any(group, self.token())
    }

    pub fn consume(&mut self, expect: Expectation) -> ParseResult<bool> {
        if expect.matches(self.token()) {
            self.advance()?;

            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn require_span(&self, from: Option<u32>) -> Span {
        Span::new(
            from.unwrap_or(self.token().span().start),
            self.token().span().end,
        )
    }

    pub fn require(&mut self, expect: Expectation, from: Option<u32>) -> ParseResult<bool> {
        if expect.matches(self.token()) {
            self.advance()?;

            return Ok(true);
        }

        let diagnostic = ExpectationDiagnostic::Token {
            actual: self.token().describe(self.source()),
            expectation: expect.describe(),
        };
        let span = self.require_span(from);

        self.raise_at(diagnostic, span)?;

        Ok(false)
    }

    /// Like `require`, but the error doesn't fail the enclosing statement, so a block such as a type statement retains
    /// its other lines.
    pub fn require_without_recovery(&mut self, expect: Expectation) -> ParseResult<bool> {
        if expect.matches(self.token()) {
            self.advance()?;

            return Ok(true);
        }

        let diagnostic = ExpectationDiagnostic::Token {
            actual: self.token().describe(self.source()),
            expectation: expect.describe(),
        };
        let span = self.require_span(None);

        self.report_at(diagnostic, span)?;

        Ok(false)
    }

    pub fn require_any(&mut self, group: &[Expectation], from: Option<u32>) -> ParseResult<bool> {
        if self.is_at_any(group) {
            self.advance()?;

            return Ok(true);
        }

        let diagnostic = ExpectationDiagnostic::OneOf {
            actual: self.token().describe(self.source()),
            expectations: group.iter().map(|e| e.describe()).collect(),
        };
        let span = self.require_span(from);

        self.raise_at(diagnostic, span)?;

        Ok(false)
    }
}
