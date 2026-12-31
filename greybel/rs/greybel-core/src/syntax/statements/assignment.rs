use greybel_symbols::contextual_keywords::{CONST, LET};

use crate::ast::{AstNode, DumpContext, NodeFieldContainer, NodeId, NodeKind, NodeStore, UnaryOp};
use crate::diagnostics::{GreybelDiagnostic, StatementDiagnostic};
use crate::error::ParseResult;
use crate::parser::Parser;
use crate::position::Span;
use crate::syntax::{Binary, BinaryOp, InvalidCodeExpression, Parenthesis};

#[derive(Debug, Clone, PartialEq, NodeFieldContainer)]
pub struct Assignment {
    #[child]
    pub variable: NodeId,
    #[child]
    pub init: NodeId,
    pub shorthand: bool,
    pub declaration: Option<Declaration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Declaration {
    Let,
    Const,
}

impl Declaration {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Let => LET,
            Self::Const => CONST,
        }
    }

    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            LET => Some(Self::Let),
            CONST => Some(Self::Const),
            _ => None,
        }
    }
}

impl AstNode for Assignment {
    fn type_name(&self) -> &'static str {
        "AssignmentStatement"
    }

    fn dump(&self, ctx: &DumpContext<'_>) -> String {
        let type_name = self.type_name();

        let declaration = self.declaration.map_or(String::new(), |declaration| {
            format!("{} ", declaration.as_str())
        });

        format!(
            "{type_name}[{}][{declaration}{} = {}]",
            ctx.location(),
            ctx.child(self.variable),
            ctx.child(self.init)
        )
    }
}

impl Assignment {
    pub fn parse(parser: &mut Parser<'_>, target: NodeId, start: Span) -> ParseResult<NodeId> {
        let scope = parser.stream.scopes.current();

        parser.advance()?;

        let assignment = parser.alloc(InvalidCodeExpression, start.open());
        let previous_assignment = parser.stream.scopes.replace_assignment(Some(assignment));
        let init = parser.parse_expr(Some(assignment))?;

        Self::finish(
            parser,
            assignment,
            target,
            init,
            false,
            (scope, previous_assignment),
        );

        Ok(assignment)
    }

    pub fn parse_shorthand(
        parser: &mut Parser<'_>,
        target: NodeId,
        operator: BinaryOp,
    ) -> ParseResult<NodeId> {
        let scope = parser.stream.scopes.current();
        let start = parser.stream.nodes.get(target).span;

        parser.advance()?;

        let assignment = parser.alloc(InvalidCodeExpression, start.open());
        let previous_assignment = parser.stream.scopes.replace_assignment(Some(assignment));
        let binary_start = parser.token().span();
        let value = parser.parse_expr(Some(assignment))?;
        let value_span = parser.stream.nodes.get(value).span;
        let right = parser
            .stream
            .nodes
            .alloc(Parenthesis { expression: value }, value_span, None);
        let left = parser.stream.nodes.clone_subtree(target);
        let binary_span = parser.span_from(&binary_start);
        let init = parser.stream.nodes.alloc(
            Binary {
                operator,
                left,
                right,
            },
            binary_span,
            scope,
        );

        Self::finish(
            parser,
            assignment,
            target,
            init,
            true,
            (scope, previous_assignment),
        );

        Ok(assignment)
    }

    pub(crate) fn check_target(parser: &mut Parser<'_>, target: NodeId) -> ParseResult<()> {
        let span = parser.stream.nodes.get(target).span;

        if parser.stream.nodes.has_optional_link(target) {
            return parser.raise_at(GreybelDiagnostic::OptionalChainAssignment, span);
        }

        if parser.stream.nodes.is_assignable(target) {
            return Ok(());
        }

        parser.raise_at(StatementDiagnostic::InvalidAssignmentTarget, span)
    }

    fn finish(
        parser: &mut Parser<'_>,
        assignment: NodeId,
        variable: NodeId,
        init: NodeId,
        shorthand: bool,
        (scope, previous_assignment): (Option<NodeId>, Option<NodeId>),
    ) {
        let end = parser.prev().span();

        parser.stream.nodes.close(assignment, &end);
        parser.stream.nodes.set_kind(
            assignment,
            Assignment {
                variable,
                init,
                shorthand,
                declaration: None,
            },
        );
        parser.stream.scopes.replace_assignment(previous_assignment);
        if let Some(scope) = scope.and_then(|s| parser.stream.scopes.pending_mut(s)) {
            scope.definitions.push(assignment);
        }
    }
}

impl NodeStore {
    fn has_optional_link(&self, id: NodeId) -> bool {
        let (optional, base) = match &self.get(id).kind {
            NodeKind::Member(member) => (member.optional, member.base),
            NodeKind::Index(index) => (index.optional, index.base),
            NodeKind::Slice(slice) => (slice.optional, slice.base),
            NodeKind::Call(call) => (call.optional, call.base),
            _ => return false,
        };

        optional || self.has_optional_link(base)
    }

    fn is_assignable(&self, id: NodeId) -> bool {
        match &self.get(id).kind {
            NodeKind::Identifier(_)
            | NodeKind::Member(_)
            | NodeKind::Index(_)
            | NodeKind::Literal(_) => true,
            NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                self.is_assignable(unary.argument)
            }
            _ => false,
        }
    }
}
