use std::borrow::Cow;

use greybel_core::syntax::Call;
use greybel_core::{Ast, LiteralValue, NodeId, NodeKind, Span};
use greybel_symbols::names::HAS_INDEX;

const REMOVE: &str = "remove";

/// `base.name`, `base[key]`, `base.hasIndex(k)`/`hasIndex(base, k)`,
/// `base.remove(k)`/`remove(base, k)`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MemberAccess {
    pub base: NodeId,
    pub key: NodeId,
    has_key_expression: bool,
}

impl MemberAccess {
    pub(crate) fn from_node(ast: &Ast, node: NodeId) -> Option<Self> {
        match ast.kind(node) {
            NodeKind::Member(member) => Some(Self {
                base: member.base,
                key: member.identifier,
                has_key_expression: false,
            }),
            NodeKind::Index(index) => Some(Self {
                base: index.base,
                key: Self::strip_parentheses(ast, index.index),
                has_key_expression: true,
            }),
            NodeKind::Call(call) => Self::from_call(ast, call, &[HAS_INDEX, REMOVE]),
            _ => None,
        }
    }

    pub(crate) fn from_call(ast: &Ast, call: &Call, functions: &[&str]) -> Option<Self> {
        let is_match = |name: Option<&str>| name.is_some_and(|name| functions.contains(&name));

        match (ast.kind(call.base), ast.list(call.arguments)) {
            (NodeKind::Member(member), &[key]) if is_match(ast.text(member.identifier)) => {
                Some(Self {
                    base: member.base,
                    key: Self::strip_parentheses(ast, key),
                    has_key_expression: true,
                })
            }
            (NodeKind::Identifier(_), &[base, key]) if is_match(ast.name(call.base)) => {
                Some(Self {
                    base,
                    key: Self::strip_parentheses(ast, key),
                    has_key_expression: true,
                })
            }
            _ => None,
        }
    }

    pub(crate) fn strip_parentheses(ast: &Ast, mut node: NodeId) -> NodeId {
        while let NodeKind::Parenthesis(parenthesis) = ast.kind(node) {
            node = parenthesis.expression;
        }

        node
    }

    /// Member name text for dot access or a string literal key; otherwise `None`.
    pub(crate) fn name_text(self, ast: &Ast) -> Option<Cow<'_, str>> {
        match ast.kind(self.key) {
            _ if !self.has_key_expression => ast.text(self.key).map(Cow::Borrowed),
            NodeKind::Literal(literal) => match literal.value {
                LiteralValue::String(text) => Some(ast.read(text)),
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn name_span(ast: &Ast, node: NodeId) -> Span {
        match ast.kind(node) {
            NodeKind::Literal(literal) => match literal.value {
                LiteralValue::String(text) => text.span(),
                _ => ast.span(node),
            },
            _ => ast.span(node),
        }
    }
}
