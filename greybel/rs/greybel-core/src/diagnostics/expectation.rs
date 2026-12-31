use crate::error::ErrorCode;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ExpectationDiagnostic {
    #[error("got {actual} where {expectation} is required")]
    Token { actual: String, expectation: String },
    #[error("got {actual} where {} is required", Self::format_one_of(.expectations))]
    OneOf {
        actual: String,
        expectations: Vec<String>,
    },
    #[error("got {actual} where number, string, or identifier is required")]
    Expression { actual: String },
    #[error("got {actual} where Identifier is required")]
    Identifier { actual: String },
    #[error("got {actual} where an identifier is required")]
    Parameter { actual: String },
}

impl ExpectationDiagnostic {
    fn format_one_of(expectations: &[String]) -> String {
        let mut distinct: Vec<String> = Vec::with_capacity(expectations.len());

        for expectation in expectations {
            if !distinct.contains(expectation) {
                distinct.push(expectation.clone());
            }
        }

        match distinct.as_slice() {
            [] => String::new(),
            [one] => one.clone(),
            [init @ .., last] => format!("{} or {last}", init.join(", ")),
        }
    }

    #[must_use]
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Token { .. }
            | Self::OneOf { .. }
            | Self::Identifier { .. }
            | Self::Parameter { .. } => ErrorCode::ExpectedToken,
            Self::Expression { .. } => ErrorCode::ExpectedExpression,
        }
    }

    #[must_use]
    pub fn hint(&self) -> Option<String> {
        None
    }
}
