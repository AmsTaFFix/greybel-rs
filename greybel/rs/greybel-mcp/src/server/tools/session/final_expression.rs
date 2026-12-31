use greybel_core::{Dialect, NodeKind, ParserOptions};

pub struct FinalExpression;

impl FinalExpression {
    pub fn split(code: &str) -> Option<(&str, &str)> {
        let ast = greybel_core::Ast::parse(code, ParserOptions::new(Dialect::Greybel)).ok()?;
        let (&last, before) = ast.body().split_last()?;

        if before.is_empty() {
            return None;
        }

        let is_expression = matches!(
            ast.kind(last),
            NodeKind::CallStatement(_)
                | NodeKind::Call(_)
                | NodeKind::Identifier(_)
                | NodeKind::Member(_)
                | NodeKind::Index(_)
                | NodeKind::Slice(_)
                | NodeKind::Literal(_)
                | NodeKind::Unary(_)
                | NodeKind::Binary(_)
                | NodeKind::Logical(_)
                | NodeKind::Bitwise(_)
                | NodeKind::Isa(_)
                | NodeKind::Map(_)
                | NodeKind::List(_)
                | NodeKind::Parenthesis(_)
                | NodeKind::ComparisonGroup(_)
                | NodeKind::Template(_)
                | NodeKind::Ternary(_)
                | NodeKind::Coalesce(_)
                | NodeKind::TypeAssertion(_)
        );

        if !is_expression {
            return None;
        }

        let span = ast.span(last);
        let start = span.start as usize;

        Some((&code[..start], code.get(start..span.end as usize)?))
    }
}
