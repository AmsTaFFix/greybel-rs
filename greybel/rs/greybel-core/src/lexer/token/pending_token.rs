use super::AnyToken;
use crate::lexer::{Lexer, TokenStream};
use crate::position::Span;

#[derive(Debug)]
pub struct PendingToken {
    pub(super) start: usize,
    pub(super) has_whitespace_before: bool,
}

impl PendingToken {
    pub(crate) fn new(start: usize, has_whitespace_before: bool) -> Self {
        Self {
            start,
            has_whitespace_before,
        }
    }

    #[must_use]
    pub fn start(&self) -> usize {
        self.start
    }

    #[must_use]
    pub fn has_whitespace_before(&self) -> bool {
        self.has_whitespace_before
    }

    #[must_use]
    pub fn span(&self, stream: &TokenStream) -> Span {
        Span::new(
            Span::to_offset(self.start),
            Span::to_offset(stream.cursor.index()),
        )
    }

    #[must_use]
    pub fn text<'src>(&self, lexer: &Lexer<'src>, stream: &TokenStream) -> &'src str {
        &lexer.source()[self.start..stream.cursor.index()]
    }

    pub fn finish<T>(self, stream: &TokenStream, build: impl FnOnce(Span, bool) -> T) -> AnyToken
    where
        T: Into<AnyToken>,
    {
        build(self.span(stream), self.has_whitespace_before).into()
    }
}
