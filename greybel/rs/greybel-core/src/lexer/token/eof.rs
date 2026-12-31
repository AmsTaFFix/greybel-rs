use std::borrow::Cow;

use super::{AnyToken, PendingToken, Token, TokenKind};
use crate::lexer::{Lexer, TokenStream};
use crate::position::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eof {
    pub(super) span: Span,
    pub(super) has_whitespace_before: bool,
}

impl Eof {
    pub const DESCRIPTION: &'static str = "EOL";
    pub const VALUE: &'static str = "<eof>";

    pub(crate) fn new(span: Span) -> Self {
        Self {
            span,
            has_whitespace_before: false,
        }
    }
}

impl Token for Eof {
    fn kind(&self) -> TokenKind {
        TokenKind::Eof
    }

    fn span(&self) -> Span {
        self.span
    }

    fn has_whitespace_before(&self) -> bool {
        self.has_whitespace_before
    }

    fn value<'s>(&self, _source: &'s str) -> Cow<'s, str> {
        Cow::Borrowed(Self::VALUE)
    }

    fn describe(&self, _source: &str) -> String {
        Self::DESCRIPTION.into()
    }
}

impl<'src> Lexer<'src> {
    pub(crate) fn scan_eof(stream: &TokenStream, token_start: PendingToken) -> AnyToken {
        token_start.finish(stream, |span, has_whitespace_before| Eof {
            span,
            has_whitespace_before,
        })
    }
}
