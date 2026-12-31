use std::fmt;

use greybel_core::{NodeId, Span};
use greybel_symbols::delimiters::LINE_COMMENT;

use super::BeautifyEmitter;
use crate::emit::EmitState;

impl BeautifyEmitter {
    pub(super) fn emit_leading_comments(&self, state: &mut EmitState<'_>, id: NodeId) {
        let Some(comments) = state.comments(id) else {
            return;
        };

        self.emit_comment_lines(state, &comments.leading_comments);
    }

    pub(super) fn emit_open_bracket_comments(state: &mut EmitState<'_>, id: NodeId) {
        let Some(comments) = state.comments(id) else {
            return;
        };

        Self::append_comments(state, &comments.open_bracket_comments, None);
    }

    pub(super) fn emit_close_bracket_comments(&self, state: &mut EmitState<'_>, id: NodeId) {
        let Some(comments) = state.comments(id) else {
            return;
        };

        self.emit_comment_lines(state, &comments.close_bracket_comments);
    }

    fn emit_comment_lines(&self, state: &mut EmitState<'_>, comments: &[Span]) {
        for &comment in comments {
            let text = CommentText::new(state.slice(comment), state.options().dev_mode);

            state.push_fmt(format_args!("{}{text}", self.indentation()));
            state.push_eol();
        }
    }

    #[must_use]
    pub(super) fn has_collection_comments(
        state: &EmitState<'_>,
        id: NodeId,
        fields: &[NodeId],
    ) -> bool {
        let has_own_comments = state.comments(id).is_some_and(|comments| {
            !comments.open_bracket_comments.is_empty()
                || !comments.close_bracket_comments.is_empty()
        });

        has_own_comments
            || fields.iter().any(|&field| {
                state.comments(field).is_some_and(|comments| {
                    !comments.leading_comments.is_empty() || !comments.trailing_comments.is_empty()
                })
            })
    }

    pub(super) fn append_collection_comments(
        state: &mut EmitState<'_>,
        id: NodeId,
        fields: &[NodeId],
    ) {
        let container = state.comments(id);

        if let Some(comments) = container {
            Self::append_comments(state, &comments.open_bracket_comments, None);
        }

        for &field in fields {
            if let Some(comments) = state.comments(field) {
                Self::append_comments(state, &comments.leading_comments, None);
                Self::append_comments(state, &comments.trailing_comments, None);
            }
        }

        if let Some(comments) = container {
            Self::append_comments(state, &comments.close_bracket_comments, None);
        }
    }

    pub(super) fn emit_trailing_comments(
        state: &mut EmitState<'_>,
        id: NodeId,
        line: Option<usize>,
    ) {
        let Some(comments) = state.comments(id) else {
            return;
        };

        Self::append_comments(state, &comments.trailing_comments, line);
    }

    pub(super) fn emit_end_trailing_comments(state: &mut EmitState<'_>, id: NodeId) {
        let Some(comments) = state.comments(id) else {
            return;
        };

        Self::append_comments(state, &comments.end_trailing_comments, None);
    }

    pub(super) fn append_comments(
        state: &mut EmitState<'_>,
        comments: &[Span],
        line: Option<usize>,
    ) {
        let dev_mode = state.options().dev_mode;

        for &comment in comments {
            state.append_comment(line, CommentText::new(state.slice(comment), dev_mode));
        }
    }

    pub(super) fn emit_blank_line(&self, state: &mut EmitState<'_>, noop: NodeId) {
        if state
            .comments(noop)
            .is_some_and(|comments| !comments.leading_comments.is_empty())
        {
            self.emit_leading_comments(state, noop);
        } else {
            self.push_indent(state);
            state.push_eol();
        }
    }
}

struct CommentText<'a> {
    text: &'a str,
    dev_mode: bool,
}

impl<'a> CommentText<'a> {
    fn new(text: &'a str, dev_mode: bool) -> Self {
        Self { text, dev_mode }
    }

    fn write_line(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
        if text.is_empty() {
            f.write_str(LINE_COMMENT)
        } else {
            write!(f, "{LINE_COMMENT} {text}")
        }
    }
}

impl fmt::Display for CommentText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body = self.text.trim();

        if !self.text.contains('\n') {
            return Self::write_line(f, body);
        }

        if self.dev_mode {
            return write!(f, "/* {body} */");
        }

        for (index, text) in body.split('\n').enumerate() {
            if index > 0 {
                f.write_str("\n")?;
            }

            Self::write_line(f, text.trim())?;
        }

        Ok(())
    }
}
