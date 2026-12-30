use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use duplex_client_driver_worker::process::{ClientProcess, Command};
use duplex_client_driver_worker::process::{PreparedProcess, StderrMode};

#[cfg(windows)]
pub use super::app_container::AppContainerChild;
#[cfg(unix)]
use super::environment::RendererEnvironment;
use super::event::{EVENTS, LogLevel};
use crate::RendererProgram;
use crate::protocol::BridgeDriver;

pub struct RendererProcess;

impl RendererProcess {
    pub fn executable(folder: &Path) -> PathBuf {
        folder.join(format!(
            "{}{}",
            RendererProgram::EXECUTABLE,
            std::env::consts::EXE_SUFFIX
        ))
    }

    /// Killed when dropped. On Windows it starts in an AppContainer; elsewhere the renderer enters its sandbox itself.
    ///
    /// # Panics
    ///
    /// Outside a `LocalSet`.
    #[cfg(unix)]
    pub fn spawn(folder: &Path) -> io::Result<PreparedProcess<BridgeDriver>> {
        Command::new(Self::executable(folder))
            .add_arg(folder)
            .allow_env(RendererEnvironment::NAMES)
            .set_stderr(Self::stderr())
            .prepare(ClientProcess)
    }

    /// Killed when dropped. On Windows it starts in an AppContainer; elsewhere the renderer enters its sandbox itself.
    ///
    /// # Panics
    ///
    /// Outside a `LocalSet`.
    #[cfg(windows)]
    pub fn spawn(folder: &Path) -> io::Result<PreparedProcess<BridgeDriver>> {
        AppContainerChild::spawn(
            &Self::executable(folder),
            &[folder.as_os_str()],
            &[folder],
            Self::stderr(),
        )
    }

    fn stderr() -> StderrMode {
        StderrMode::capture_lines(|line| EVENTS.log(LogLevel::Error, format!("renderer: {line}")))
    }
}
