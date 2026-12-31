use std::error::Error;
use std::fmt;

#[derive(Debug, thiserror::Error)]
pub enum TargetFailure {
    #[error("the connection closed")]
    Disconnect,
    #[error(transparent)]
    Connection(Box<dyn Error + Send + Sync>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploySubject {
    pub(crate) target: &'static str,
    pub(crate) asset_folder: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum DeployFailure {
    #[error(
        "Grey Hack closed the connection during the deploy: the game exited, froze, or stopped the message hook"
    )]
    Disconnect,
    #[error("{subject}: {source}")]
    Connection {
        subject: DeploySubject,
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("{subject}: {message}")]
    Script {
        subject: DeploySubject,
        message: String,
    },
}

impl fmt::Display for DeploySubject {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.asset_folder {
            Some(folder) => write!(
                formatter,
                "{} couldn't write the assets to {folder}",
                self.target
            ),
            None => write!(formatter, "{} deploy failed", self.target),
        }
    }
}

impl DeployFailure {
    pub(crate) fn from_target(failure: TargetFailure, subject: DeploySubject) -> Self {
        match failure {
            TargetFailure::Disconnect => Self::Disconnect,
            TargetFailure::Connection(source) => Self::Connection { subject, source },
        }
    }
}
