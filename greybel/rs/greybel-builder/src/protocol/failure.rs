use std::fmt;

use super::BuildFailure;

#[cfg(feature = "program")]
impl BuildFailure {
    pub(crate) fn create_invalid(message: impl Into<String>) -> Self {
        Self::Invalid {
            message: message.into(),
            location: None,
        }
    }

    pub(crate) fn from_uri_error(error: impl std::fmt::Display) -> Self {
        Self::create_invalid(error.to_string())
    }
}

#[cfg(feature = "program")]
impl From<greybel_deploy::SizeViolation> for BuildFailure {
    fn from(violation: greybel_deploy::SizeViolation) -> Self {
        Self::create_invalid(violation.0)
    }
}

#[cfg(feature = "game")]
impl From<greybel_deploy::DeployFailure> for BuildFailure {
    fn from(failure: greybel_deploy::DeployFailure) -> Self {
        Self::Unreachable {
            message: failure.to_string(),
        }
    }
}

#[cfg(feature = "game")]
impl From<greyhack_message_hook_client::HookUnreachable> for BuildFailure {
    fn from(failure: greyhack_message_hook_client::HookUnreachable) -> Self {
        Self::Unreachable {
            message: failure.to_string(),
        }
    }
}

impl fmt::Display for BuildFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { message, .. } | Self::Unreachable { message } => {
                formatter.write_str(message)
            }
            Self::Unavailable => {
                formatter.write_str("Grey Hack is not available in this environment.")
            }
        }
    }
}
