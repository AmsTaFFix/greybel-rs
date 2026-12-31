use super::Parser;
use crate::ast::{Comment, NodeId};
use crate::error::ParseResult;
use crate::lexer::{self, Token};
use crate::position::Span;
use crate::syntax::Noop;

impl Comment {
    fn from_token(token: &lexer::Comment, source: &str) -> Self {
        Self {
            span: token.span(),
            text_span: token.text_span(),
            is_multiline: token.text(source).contains('\n'),
        }
    }
}

impl Parser<'_> {
    fn comment(&self) -> Comment {
        let token = self.token().as_comment().expect("the token is a comment");

        Comment::from_token(token, self.source())
    }

    #[must_use]
    pub fn shares_line_with_previous(&self) -> bool {
        self.stream.tokens.has_previous()
            && !self
                .lexer
                .has_line_break(self.prev().span().start, self.token().span().start)
    }

    pub(crate) fn register_comment(&mut self) {
        let comment = self.comment();

        self.stream.chunk_data.current_mut().comments.push(comment);
    }

    fn attach_comment(&mut self) {
        let shares_line = self.shares_line_with_previous();
        let comment = self.comment();

        if self.preserves_comments() {
            match self.stream.comments.last_statement() {
                Some(last) if shares_line => {
                    self.stream
                        .nodes
                        .comments_mut(last)
                        .trailing_comments
                        .push(comment.text_span);
                }
                None if shares_line => self
                    .stream
                    .comments
                    .push_same_line_comment(comment.text_span),
                _ => self.stream.comments.push_comment(comment.text_span),
            }
        }

        self.stream.chunk_data.current_mut().comments.push(comment);
    }

    pub fn consume_noop(&mut self) -> ParseResult<()> {
        loop {
            if self.token().is_comment() {
                self.attach_comment();
            } else if !self.token().is_eol() {
                return Ok(());
            }

            self.advance()?;
        }
    }

    pub(crate) fn consume_noop_statement(&mut self) -> ParseResult<()> {
        let mut follows_eol = false;

        loop {
            if self.token().is_comment() {
                self.attach_comment();
                follows_eol = false;
            } else if self.token().is_eol() {
                if follows_eol && self.preserves_comments() {
                    self.push_comment_statement();

                    let span = Span::empty(self.token().span().start);
                    let noop = self.alloc(Noop, span);

                    self.stream.blocks.push_statement(noop);
                }

                follows_eol = true;
            } else {
                return Ok(());
            }

            self.advance()?;
        }
    }

    pub fn attach_pending_comments(&mut self, item: NodeId) {
        if !self.preserves_comments() {
            return;
        }

        if self.stream.comments.has_leading_comments() {
            let comments = self.stream.comments.take_comments();

            self.stream.nodes.comments_mut(item).leading_comments = comments;
        }

        self.attach_same_line_comments(item);
        self.stream.comments.set_last_statement(Some(item));
    }

    fn attach_same_line_comments(&mut self, item: NodeId) {
        let comments = self.stream.comments.take_same_line_comments();

        if !comments.is_empty() {
            self.stream
                .nodes
                .comments_mut(item)
                .trailing_comments
                .splice(0..0, comments);
        }
    }

    pub fn set_last_statement(&mut self, item: NodeId) {
        self.stream.comments.set_last_statement(Some(item));
    }

    pub(crate) fn begin_statement_comments(&mut self) {
        if !self.preserves_comments() {
            return;
        }

        match self.stream.comments.last_statement() {
            Some(last) => self.attach_same_line_comments(last),
            None => {
                for comment in self.stream.comments.take_same_line_comments() {
                    self.stream.comments.push_comment(comment);
                }
            }
        }

        self.stream.comments.set_last_statement(None);
    }

    pub fn flush_pending_comments(&mut self) {
        if !self.preserves_comments() {
            return;
        }

        self.push_comment_statement();
        self.stream.comments.set_last_statement(None);
    }

    fn push_comment_statement(&mut self) {
        let mut comments = self.stream.comments.take_comments();

        comments.extend(self.stream.comments.take_same_line_comments());
        if comments.is_empty() {
            return;
        }

        let span = if self.stream.tokens.has_previous() {
            Span::empty(self.prev().span().end)
        } else {
            Span::empty(self.token().span().start)
        };
        let noop = self.alloc(Noop, span);

        self.stream.nodes.comments_mut(noop).leading_comments = comments;
        self.stream.blocks.push_statement(noop);
    }

    pub(crate) fn parse_collection_comments<T>(
        &mut self,
        container: NodeId,
        parse: impl FnOnce(&mut Self) -> ParseResult<T>,
    ) -> ParseResult<T> {
        let outer = std::mem::take(&mut self.stream.comments);
        let result = parse(self);

        if self.preserves_comments() {
            let mut comments = self.stream.comments.take_comments();

            comments.extend(self.stream.comments.take_same_line_comments());
            if !comments.is_empty() {
                self.stream
                    .nodes
                    .comments_mut(container)
                    .close_bracket_comments
                    .extend(comments);
            }
        }

        self.stream.comments = outer;

        result
    }

    pub(crate) fn attach_open_bracket_comments(&mut self, container: NodeId) {
        let comments = self.stream.comments.take_same_line_comments();

        if !comments.is_empty() {
            self.stream
                .nodes
                .comments_mut(container)
                .open_bracket_comments = comments;
        }
    }

    fn has_same_line_comment(&self) -> bool {
        self.preserves_comments() && self.token().is_comment() && self.shares_line_with_previous()
    }

    pub fn consume_end_trailing_comment(&mut self) -> ParseResult<()> {
        if !self.has_same_line_comment() {
            return Ok(());
        }

        let comment = self.comment();
        let value = comment.text_span;

        self.stream.chunk_data.current_mut().comments.push(comment);
        if let Some(&last) = self.stream.blocks.top_mut().body_mut().last() {
            self.stream
                .nodes
                .comments_mut(last)
                .end_trailing_comments
                .push(value);
        }

        self.advance()
    }

    pub fn consume_inline_comment(&mut self, target: NodeId) -> ParseResult<()> {
        if self.preserves_comments() {
            self.attach_same_line_comments(target);
        }

        if !self.has_same_line_comment() {
            return Ok(());
        }

        let comment = self.comment();
        let value = comment.text_span;

        self.stream.chunk_data.current_mut().comments.push(comment);
        self.stream
            .nodes
            .comments_mut(target)
            .trailing_comments
            .push(value);

        self.advance()
    }
}
