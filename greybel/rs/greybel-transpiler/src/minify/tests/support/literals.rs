use greybel_core::{Span, TextSpan};

use super::super::*;

pub fn create_string_literal() -> Literal {
    Literal {
        value: LiteralValue::String(TextSpan::new(Span::new(1, 5))),
        has_negation: false,
    }
}

pub fn create_number_literal() -> Literal {
    Literal {
        value: LiteralValue::Number(12.0),
        has_negation: false,
    }
}
