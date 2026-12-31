#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeCommentContainer {
    pub leading_comments: Vec<Span>,
    pub trailing_comments: Vec<Span>,
    pub end_trailing_comments: Vec<Span>,
    /// Same-line comments after a collection's opening bracket.
    pub open_bracket_comments: Vec<Span>,
    /// Own-line comments before a collection's closing bracket.
    pub close_bracket_comments: Vec<Span>,
}

use crate::position::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comment {
    pub span: Span,
    pub text_span: Span,
    pub is_multiline: bool,
}
