use crate::ast::{AstNode, DumpContext, NodeFieldContainer, NodeId};
use crate::parser::Parser;

#[derive(Debug, Clone, Copy, PartialEq, Eq, NodeFieldContainer)]
pub struct EmptyExpression;

impl EmptyExpression {
    pub(crate) fn alloc_at_prev(parser: &mut Parser<'_>) -> NodeId {
        let span = parser.prev().span();

        parser.alloc(Self, span)
    }
}

impl AstNode for EmptyExpression {
    fn type_name(&self) -> &'static str {
        "EmptyExpression"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!("{}[{}][]", self.type_name(), ctx.location())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, NodeFieldContainer)]
pub struct UnknownExpression;

impl AstNode for UnknownExpression {
    fn type_name(&self) -> &'static str {
        "Unknown"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!("{}[{}][]", self.type_name(), ctx.location())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, NodeFieldContainer)]
pub struct InvalidCodeExpression;

impl AstNode for InvalidCodeExpression {
    fn type_name(&self) -> &'static str {
        "InvalidCodeExpression"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!("{}[{}][]", self.type_name(), ctx.location())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, NodeFieldContainer)]
pub struct Noop;

impl AstNode for Noop {
    fn type_name(&self) -> &'static str {
        "NoopStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        format!("{}[{}][]", self.type_name(), ctx.location())
    }
}
