use std::borrow::Cow;

pub use greybel_symbols::Keyword;

use super::{AnyToken, PendingToken, Token, TokenKind};
use crate::diagnostics::LexerDiagnostic;
use crate::lexer::{CompoundStart, LexResult, Lexer, TokenStream};
use crate::position::Span;

pub const KEYWORDS: &[Keyword] = &[
    Keyword::If,
    Keyword::In,
    Keyword::Or,
    Keyword::And,
    Keyword::Isa,
    Keyword::For,
    Keyword::Not,
    Keyword::New,
    Keyword::EndIf,
    Keyword::EndFunction,
    Keyword::EndWhile,
    Keyword::EndFor,
    Keyword::Then,
    Keyword::Else,
    Keyword::Break,
    Keyword::While,
    Keyword::ElseIf,
    Keyword::Return,
    Keyword::Function,
    Keyword::Continue,
    Keyword::Repeat,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeywordToken {
    pub(super) span: Span,
    pub(super) has_whitespace_before: bool,
    pub(super) keyword: Keyword,
}

impl KeywordToken {
    #[must_use]
    pub fn describe_keyword(keyword: Keyword) -> String {
        format!("Keyword({})", keyword.as_str())
    }
}

impl Token for KeywordToken {
    fn kind(&self) -> TokenKind {
        TokenKind::Keyword
    }

    fn span(&self) -> Span {
        self.span
    }

    fn has_whitespace_before(&self) -> bool {
        self.has_whitespace_before
    }

    fn value<'s>(&self, _source: &'s str) -> Cow<'s, str> {
        Cow::Borrowed(self.keyword.as_str())
    }

    fn describe(&self, _source: &str) -> String {
        Self::describe_keyword(self.keyword)
    }

    fn keyword(&self) -> Option<Keyword> {
        Some(self.keyword)
    }
}

impl<'src> Lexer<'src> {
    pub(super) fn finish_keyword(
        stream: &TokenStream,
        keyword: Keyword,
        token_start: PendingToken,
    ) -> AnyToken {
        token_start.finish(stream, |span, has_whitespace_before| KeywordToken {
            span,
            has_whitespace_before,
            keyword,
        })
    }

    pub(super) fn scan_compound_keyword(
        &self,
        stream: &mut TokenStream,
        start: &CompoundStart,
        token_start: PendingToken,
    ) -> LexResult {
        let bytes = self.source.as_bytes();
        let mut position = stream.cursor.index();

        while bytes
            .get(position)
            .copied()
            .is_some_and(Lexer::is_whitespace)
        {
            position += 1;
        }

        let second_start = position;

        position = Lexer::identifier_end(bytes, position);

        let second = &self.source[second_start..position];

        if let Some(keyword) = start.find_keyword(second) {
            stream.cursor.set(position);

            return Ok(Self::finish_keyword(stream, keyword, token_start));
        }

        if start.is_standalone {
            return Ok(Self::finish_keyword(stream, start.first, token_start));
        }

        stream.cursor.set(position);

        let related_keywords = start.endings.iter().map(|&(text, _)| text).collect();

        self.raise_at(
            stream,
            token_start,
            LexerDiagnostic::MissingRelatedKeyword {
                first: start.first.as_str(),
                related_keywords,
            },
        )
    }
}
