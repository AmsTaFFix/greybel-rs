use greybel_core::{Ast, BinaryOp, LiteralValue, LogicalOp, NodeId, NodeKind, UnaryOp};

/// How tightly an expression holds together, in the order of the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Extension,
    Or,
    And,
    Not,
    Isa,
    Comparison,
    Sum,
    Product,
    Negation,
    New,
    Power,
    Number,
    Value,
}

impl Level {
    pub fn of(ast: &Ast, node: NodeId) -> Self {
        match ast.kind(node) {
            NodeKind::Identifier(_)
            | NodeKind::Member(_)
            | NodeKind::Index(_)
            | NodeKind::Slice(_)
            | NodeKind::Call(_)
            | NodeKind::List(_)
            | NodeKind::Map(_)
            | NodeKind::Parenthesis(_)
            | NodeKind::Template(_) => Self::Value,
            NodeKind::Literal(literal) if literal.has_negation => Self::Negation,
            NodeKind::Literal(literal) => match literal.value {
                LiteralValue::Number(_) => Self::Number,
                _ => Self::Value,
            },
            NodeKind::Unary(unary) => match unary.operator {
                UnaryOp::Not => Self::Not,
                UnaryOp::Negate => Self::Negation,
                UnaryOp::New => Self::New,
                UnaryOp::AddressOf => Self::Power,
            },
            NodeKind::Logical(logical) => match logical.operator {
                LogicalOp::And => Self::And,
                LogicalOp::Or => Self::Or,
            },
            NodeKind::Isa(_) => Self::Isa,
            NodeKind::ComparisonGroup(_) => Self::Comparison,
            NodeKind::Binary(binary) => match binary.operator {
                BinaryOp::Add | BinaryOp::Subtract => Self::Sum,
                BinaryOp::Multiply | BinaryOp::Divide | BinaryOp::Modulo => Self::Product,
                BinaryOp::Power => Self::Power,
                _ => Self::Comparison,
            },
            _ => Self::Extension,
        }
    }

    /// Whether an expression of this level needs parentheses in the place of `child` in `parent`.
    pub fn needs_parentheses(self, ast: &Ast, parent: NodeId, child: NodeId) -> bool {
        match ast.kind(parent) {
            NodeKind::Index(index) => index.base == child && self < Self::Value,
            NodeKind::Slice(slice) => slice.base == child && self < Self::Value,
            NodeKind::Call(call) => call.base == child && self < Self::Value,
            NodeKind::Binary(binary) => {
                let level = Self::of(ast, parent);

                self < level
                    || self == level && (binary.right == child || level == Self::Comparison)
            }
            NodeKind::Logical(logical) => {
                let level = Self::of(ast, parent);

                self < level || self == level && logical.right == child
            }
            NodeKind::Isa(_) | NodeKind::ComparisonGroup(_) => self <= Self::of(ast, parent),
            NodeKind::Unary(_) => self < Self::of(ast, parent),
            NodeKind::Member(_)
            | NodeKind::Bitwise(_)
            | NodeKind::Ternary(_)
            | NodeKind::Coalesce(_)
            | NodeKind::TypeAssertion(_) => self < Self::Value,
            _ => false,
        }
    }
}
