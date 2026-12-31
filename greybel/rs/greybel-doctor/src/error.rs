use greybel_toolchain::ToolchainError;
use greyhack_setup::SetupError;

#[derive(Debug, thiserror::Error)]
pub enum DoctorError {
    #[error("{0}")]
    Setup(#[from] SetupError),
    #[error("{0}")]
    Toolchain(#[from] ToolchainError),
    #[error("{0}")]
    Update(String),
    #[error("{0}")]
    Daemon(String),
    #[error("{0}")]
    DaemonBusy(String),
    #[error("{0}")]
    Unavailable(String),
}
