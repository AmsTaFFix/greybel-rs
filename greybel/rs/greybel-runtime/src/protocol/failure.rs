use std::fmt;

use super::{EvaluationFailure, LaunchFailure};

#[cfg(feature = "program")]
impl LaunchFailure {
    pub(crate) fn create_invalid(message: impl Into<String>) -> Self {
        Self::Invalid {
            message: message.into(),
            location: None,
        }
    }

    #[cfg(feature = "game")]
    pub(crate) fn create_unreachable(message: impl Into<String>) -> Self {
        Self::Unreachable {
            message: message.into(),
        }
    }
}

impl fmt::Display for LaunchFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { message, .. } | Self::Unreachable { message } => {
                formatter.write_str(message)
            }
            Self::Unavailable => {
                formatter.write_str("Grey Hack is not available in this environment.")
            }
            Self::Busy => formatter.write_str("A program is already active."),
        }
    }
}

#[cfg(feature = "program")]
impl EvaluationFailure {
    pub(crate) fn from_message(message: impl Into<String>) -> Self {
        Self::CodeError {
            message: message.into(),
        }
    }
}

impl fmt::Display for EvaluationFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CodeError { message } => formatter.write_str(message),
            Self::ActiveProgram => {
                formatter.write_str("Pause the program before inspection or evaluation.")
            }
        }
    }
}
