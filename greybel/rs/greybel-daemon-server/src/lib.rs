mod access;
#[cfg(feature = "program")]
mod daemon;
#[cfg(all(
    any(feature = "program", feature = "launch"),
    not(target_family = "wasm")
))]
mod native;
mod program;
pub mod protocol;
mod task_kind;
#[cfg(all(feature = "web", target_family = "wasm"))]
mod web;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod daemon_client;
    pub mod daemon_host_client;
    pub mod daemon_host_provider;
    pub mod daemon_provider;
    pub mod task_client;
    pub mod task_provider;
}

pub use access::DaemonAccess;
#[cfg(feature = "program")]
pub use daemon::{
    ConnectionPolicy, Daemon, DaemonReplacement, Platform, ProgramEnd, ProgramInstance,
    ProgramLauncher, ProgramLocation, ServiceLink, ToolchainInstallMode, ToolchainProvider,
    UnavailableFeature, UpdateTarget,
};
#[cfg(all(feature = "launch", not(target_family = "wasm")))]
pub use native::{
    BlockCause, DaemonControl, DaemonLaunch, DaemonProcess, DaemonRun, DaemonShutdown, LockFile,
    LockGuard, NativeDriver, NativeRolePair, NativeTransport, ProgramBlock,
};
#[cfg(all(feature = "program", not(target_family = "wasm")))]
pub use native::{DaemonProgram, NativeDaemon, NativeOptions, ServeError};
#[cfg(all(feature = "web", target_family = "wasm"))]
pub use web::{WebDaemon, WebDriver, WebRolePair, WebTransport};

pub const DAEMON_IDLE_TIMEOUT: std::time::Duration =
    std::time::Duration::from_secs(protocol::client::DEFAULT_IDLE_TIMEOUT_SECONDS as u64);

/// Environment variable that marks a program the daemon supervises: its value is the task id, and the program's
/// standard input and output carry the task protocol.
pub const TASK_VARIABLE: &str = "GREYBEL_TASK";
