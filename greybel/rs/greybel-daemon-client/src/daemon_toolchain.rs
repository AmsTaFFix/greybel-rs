use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use greybel_daemon_server::{DaemonAccess, DaemonRun};
use greybel_toolchain::ReleaseArchive;
use tokio::process::Command;
use tokio::time::timeout;

use crate::UpdateRefusal;

/// Only programs of its own version can reach a daemon with another duplex core major version.
#[derive(Debug, Clone)]
pub struct DaemonToolchain {
    pub pid: u32,
    pub version: String,
    folder: PathBuf,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum DaemonToolchainError {
    #[error("{} is missing; end process {pid} to stop the daemon", program.display())]
    Absence { program: PathBuf, pid: u32 },
    #[error("{} can't start: {message}", program.display())]
    Spawn { program: PathBuf, message: String },
    #[error("{} didn't end within {} s", program.display(), DaemonToolchain::COMMAND_TIMEOUT.as_secs())]
    Timeout { program: PathBuf },
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Failure(String),
}

impl DaemonToolchain {
    /// An update can download the version's programs.
    const COMMAND_TIMEOUT: Duration = Duration::from_secs(300);
    const FAILURE_LABEL: &str = "Daemon error: ";
    const FOLDER_VARIABLE: &str = "GREYBEL_DAEMON_FOLDER";

    #[must_use]
    pub fn find(access: &DaemonAccess) -> Option<Self> {
        let run = DaemonRun::find(&access.run_lock()).ok().flatten()?;

        Some(Self {
            pid: run.pid,
            folder: run.toolchain_folder?.join(&run.toolchain),
            version: run.toolchain,
        })
    }

    /// The daemon refuses while tasks run, unless `force` stops them. Without `version`, it takes the newest release.
    pub async fn update(
        &self,
        access: &DaemonAccess,
        version: Option<&str>,
        force: bool,
    ) -> Result<(), DaemonToolchainError> {
        let mut arguments: Vec<OsString> = vec![
            "daemon".into(),
            "update".into(),
            "--port".into(),
            access.port.to_string().into(),
        ];

        if let Some(version) = version {
            arguments.extend(["--version".into(), version.into()]);
        }

        if force {
            arguments.push("--force".into());
        }

        self.run("greybel", &arguments, access).await
    }

    pub async fn stop(&self, access: &DaemonAccess) -> Result<(), DaemonToolchainError> {
        let arguments = [
            "stop".into(),
            "--port".into(),
            access.port.to_string().into(),
            "--token-file".into(),
            access.token_file.clone().into_os_string(),
        ];

        self.run("greybel-daemon", &arguments, access).await
    }

    async fn run(
        &self,
        name: &str,
        arguments: &[OsString],
        access: &DaemonAccess,
    ) -> Result<(), DaemonToolchainError> {
        let program = ReleaseArchive::resolve_program_path(&self.folder, name);

        if !program.is_file() {
            return Err(DaemonToolchainError::Absence {
                program,
                pid: self.pid,
            });
        }

        let mut command = Command::new(&program);

        command
            .args(arguments)
            .stdin(Stdio::null())
            .kill_on_drop(true);

        if let Some(folder) = access.token_file.parent() {
            command.env(Self::FOLDER_VARIABLE, folder);
        }

        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

        let output = match timeout(Self::COMMAND_TIMEOUT, command.output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(error)) => {
                return Err(DaemonToolchainError::Spawn {
                    program,
                    message: error.to_string(),
                });
            }
            Err(_) => return Err(DaemonToolchainError::Timeout { program }),
        };

        if output.status.success() {
            return Ok(());
        }

        let text = String::from_utf8_lossy(&output.stderr);
        let message = text.trim();

        if message.is_empty() {
            return Err(DaemonToolchainError::Failure(format!(
                "{} ended with {}",
                program.display(),
                output.status
            )));
        }

        let message = message
            .strip_prefix(Self::FAILURE_LABEL)
            .unwrap_or(message)
            .to_owned();

        Err(if message.contains(UpdateRefusal::BUSY_TEXT) {
            DaemonToolchainError::Busy(message)
        } else {
            DaemonToolchainError::Failure(message)
        })
    }
}
