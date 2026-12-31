use crate::error::ErrorCode;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FunctionDiagnostic {
    #[error("parameter default value must be a literal value")]
    NonLiteralDefault,
}

impl FunctionDiagnostic {
    #[must_use]
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::NonLiteralDefault => ErrorCode::InvalidDefaultValue,
        }
    }

    #[must_use]
    pub fn hint(&self) -> Option<String> {
        match self {
            Self::NonLiteralDefault => {
                Some("Only numbers, strings, booleans and null are allowed as defaults in strict mode and MiniScript; GreyScript and Greybel accept any expression otherwise".into())
            }
        }
    }
}
