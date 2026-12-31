use std::borrow::Cow;

use greybel_symbols::delimiters::{ESCAPED_QUOTE, QUOTE};

use super::{PendingToken, Token, TokenKind};
use crate::ast::TextSpan;
use crate::diagnostics::LexerDiagnostic;
use crate::error::ParseError;
use crate::lexer::{LexResult, Lexer, TokenStream};
use crate::position::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringLiteral {
    pub(super) span: Span,
    pub(super) has_whitespace_before: bool,
    pub(super) has_escapes: bool,
    pub(super) template: bool,
}

impl StringLiteral {
    #[must_use]
    pub fn unescaped_text<'s>(&self, source: &'s str) -> Cow<'s, str> {
        self.text().read(source)
    }

    #[must_use]
    pub fn raw<'s>(&self, source: &'s str) -> &'s str {
        self.span.bytes().map_or("", |bytes| &source[bytes])
    }

    #[must_use]
    pub fn text(&self) -> TextSpan {
        let quote = Span::to_offset(QUOTE.len());
        let start = self.span.start + quote + u32::from(self.template);
        let inner = Span::new(start, self.span.end.saturating_sub(quote).max(start));

        if self.has_escapes {
            TextSpan::with_escapes(inner)
        } else {
            TextSpan::new(inner)
        }
    }
}

impl Token for StringLiteral {
    fn kind(&self) -> TokenKind {
        TokenKind::StringLiteral
    }

    fn span(&self) -> Span {
        self.span
    }

    fn has_whitespace_before(&self) -> bool {
        self.has_whitespace_before
    }

    fn value<'s>(&self, source: &'s str) -> Cow<'s, str> {
        self.unescaped_text(source)
    }

    fn describe(&self, source: &str) -> String {
        format!("String({})", self.unescaped_text(source))
    }

    fn display_value<'s>(&self, source: &'s str) -> Cow<'s, str> {
        Cow::Borrowed(self.raw(source))
    }

    fn as_string(&self) -> Option<&StringLiteral> {
        (!self.template).then_some(self)
    }
}

impl<'src> Lexer<'src> {
    pub(crate) fn scan_string(
        &self,
        stream: &mut TokenStream,
        token_start: PendingToken,
    ) -> LexResult {
        stream.cursor.advance(QUOTE.len());

        let multiline = self.grammar().multiline_strings;
        let mut has_closing_quote = false;
        let mut has_escapes = false;

        while !self.is_at_end(stream) {
            if self.starts_with(stream, ESCAPED_QUOTE) {
                has_escapes = true;
                stream.cursor.advance(ESCAPED_QUOTE.len());
            } else if self.starts_with(stream, QUOTE) {
                has_closing_quote = true;
                break;
            } else if !multiline && Lexer::is_end_of_line(self.code_at(stream, 0)) {
                break;
            } else {
                stream.cursor.advance(1);
            }
        }

        if !has_closing_quote {
            let error =
                ParseError::from_lexer(LexerDiagnostic::UnclosedString, token_start.span(stream));

            return self.raise(stream, token_start, error);
        }

        stream.cursor.advance(QUOTE.len());

        Ok(
            token_start.finish(stream, |span, has_whitespace_before| StringLiteral {
                span,
                has_whitespace_before,
                has_escapes,
                template: false,
            }),
        )
    }

    pub(crate) fn scan_template(
        &self,
        stream: &mut TokenStream,
        token_start: PendingToken,
    ) -> LexResult {
        let scan = TemplateScan::new(self.source(), self.grammar().multiline_strings);

        let Some(shape) = scan.template(stream.cursor.index()) else {
            stream.cursor.set(self.source().len());

            let error =
                ParseError::from_lexer(LexerDiagnostic::UnclosedString, token_start.span(stream));

            return self.raise(stream, token_start, error);
        };

        stream.cursor.set(shape.end);

        Ok(
            token_start.finish(stream, |span, has_whitespace_before| StringLiteral {
                span,
                has_whitespace_before,
                has_escapes: true,
                template: true,
            }),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateShape {
    pub placeholders: Vec<Span>,
    pub end: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct TemplateScan<'a> {
    source: &'a [u8],
    multiline: bool,
}

impl<'a> TemplateScan<'a> {
    #[must_use]
    pub fn new(source: &'a str, multiline: bool) -> Self {
        Self {
            source: source.as_bytes(),
            multiline,
        }
    }

    #[must_use]
    pub fn template(self, start: usize) -> Option<TemplateShape> {
        let mut index = start + TEMPLATE_START.len();
        let mut placeholders = Vec::new();

        while index < self.source.len() {
            let tail = &self.source[index..];

            if tail.starts_with(ESCAPED_QUOTE.as_bytes())
                || tail.starts_with(ESCAPED_OPEN_BRACE.as_bytes())
                || tail.starts_with(ESCAPED_CLOSE_BRACE.as_bytes())
            {
                index += 2;
            } else if tail.starts_with(QUOTE.as_bytes()) {
                return Some(TemplateShape {
                    placeholders,
                    end: index + QUOTE.len(),
                });
            } else if tail[0] == b'{' {
                let end = self.placeholder_end(index + 1)?;

                placeholders.push(Span::new(Span::to_offset(index + 1), Span::to_offset(end)));
                index = end + 1;
            } else if !self.multiline && Lexer::is_end_of_line(tail[0]) {
                return None;
            } else {
                index += 1;
            }
        }

        None
    }

    fn placeholder_end(self, start: usize) -> Option<usize> {
        let mut index = start;
        let mut depth = 0_usize;

        while index < self.source.len() {
            let tail = &self.source[index..];

            if tail.starts_with(TEMPLATE_START.as_bytes()) {
                index = self.template(index)?.end;
            } else if tail.starts_with(QUOTE.as_bytes()) {
                index = self.string_end(index + QUOTE.len())?;
            } else if tail[0] == b'{' {
                depth += 1;
                index += 1;
            } else if tail[0] == b'}' {
                if depth == 0 {
                    return Some(index);
                }

                depth -= 1;
                index += 1;
            } else if !self.multiline && Lexer::is_end_of_line(tail[0]) {
                return None;
            } else {
                index += 1;
            }
        }

        None
    }

    fn string_end(self, start: usize) -> Option<usize> {
        let mut index = start;

        while index < self.source.len() {
            let tail = &self.source[index..];

            if tail.starts_with(ESCAPED_QUOTE.as_bytes()) {
                index += ESCAPED_QUOTE.len();
            } else if tail.starts_with(QUOTE.as_bytes()) {
                return Some(index + QUOTE.len());
            } else if !self.multiline && Lexer::is_end_of_line(tail[0]) {
                return None;
            } else {
                index += 1;
            }
        }

        None
    }
}

pub const TEMPLATE_START: &str = "#\"";
pub const ESCAPED_OPEN_BRACE: &str = "{{";
pub const ESCAPED_CLOSE_BRACE: &str = "}}";
