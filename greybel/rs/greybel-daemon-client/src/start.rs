use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use greybel_daemon_server::protocol::client::ToolchainRequest;
use greybel_daemon_server::{DaemonAccess, DaemonLaunch, DaemonProcess, ProgramBlock};
use greybel_toolchain::{ReleaseArchive, Toolchain, ToolchainError, ToolchainStore};

use crate::{ConnectFailure, DaemonHostClient};

#[derive(Clone, Debug)]
pub struct ClientToolchain {
    store: ToolchainStore,
    version: String,
    programs: Option<PathBuf>,
}

impl ClientToolchain {
    #[must_use]
    pub fn new(store: ToolchainStore, version: &str, programs: Option<PathBuf>) -> Self {
        Self {
            store,
            version: version.to_owned(),
            programs,
        }
    }

    #[must_use]
    pub const fn store(&self) -> &ToolchainStore {
        &self.store
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub fn request(&self) -> ToolchainRequest {
        ToolchainRequest {
            version: self.version.clone(),
            requirement: None,
        }
    }

    #[must_use]
    pub fn resolve_program_path(&self, name: &str) -> PathBuf {
        ReleaseArchive::resolve_program_path(&self.store.folder().join(&self.version), name)
    }

    /// Programs with the download mark are downloaded instead: checking their version would make the system block
    /// them, and macOS would show a dialog for each.
    pub fn install(&self) -> Result<Toolchain, ToolchainError> {
        let programs = self.programs.as_deref().filter(|folder| {
            !ReleaseArchive::PROGRAMS
                .into_iter()
                .filter(|name| *name != "greybel")
                .any(|name| {
                    ProgramBlock::has_download_mark(&ReleaseArchive::resolve_program_path(
                        folder, name,
                    ))
                })
        });

        self.store.find_or_install_from(&self.version, programs)
    }
}

#[derive(Clone, Debug)]
pub struct DaemonCommand {
    process: DaemonProcess,
    automatic_update: Option<String>,
    toolchain: Option<ClientToolchain>,
}

impl DaemonCommand {
    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        arguments: impl IntoIterator<Item = impl Into<OsString>>,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            process: DaemonProcess::new(program, arguments, idle_timeout),
            automatic_update: None,
            toolchain: None,
        }
    }

    #[must_use]
    pub fn from_toolchain(toolchain: ClientToolchain, idle_timeout: Duration) -> Self {
        Self {
            process: DaemonProcess::new(
                toolchain.resolve_program_path("greybel-daemon"),
                [
                    OsString::from("--toolchains"),
                    toolchain.store.folder().as_os_str().to_owned(),
                ],
                idle_timeout,
            ),
            automatic_update: None,
            toolchain: Some(toolchain),
        }
    }

    #[must_use]
    pub fn from_process(process: DaemonProcess) -> Self {
        Self {
            process,
            automatic_update: None,
            toolchain: None,
        }
    }

    #[must_use]
    pub fn with_automatic_update(mut self, version: impl Into<String>) -> Self {
        self.automatic_update = Some(version.into());

        self
    }

    #[must_use]
    pub const fn toolchain(&self) -> Option<&ClientToolchain> {
        self.toolchain.as_ref()
    }

    #[must_use]
    pub fn toolchain_request(&self) -> Option<ToolchainRequest> {
        self.toolchain.as_ref().map(ClientToolchain::request)
    }

    pub(crate) fn program(&self) -> &Path {
        self.process.program()
    }

    pub(crate) fn automatic_update(&self) -> Option<&str> {
        self.automatic_update.as_deref()
    }

    pub(crate) async fn install_toolchain(&self) -> Result<(), ConnectFailure> {
        let Some(toolchain) = self.toolchain.clone() else {
            return Ok(());
        };
        let version = toolchain.version.clone();
        let to_failure = |message: String| ConnectFailure::Toolchain {
            version: version.clone(),
            message,
        };

        tokio::task::spawn_blocking(move || toolchain.install())
            .await
            .map_err(|error| to_failure(error.to_string()))?
            .map(drop)
            .map_err(|error| to_failure(error.to_string()))
    }

    pub(crate) async fn start(
        &self,
        access: &DaemonAccess,
    ) -> Result<DaemonLaunch, ConnectFailure> {
        self.process.start(access).await.map_err(|source| {
            match ProgramBlock::from_spawn_error(self.process.program(), &source) {
                Some(block) => ConnectFailure::Block(block),
                None => ConnectFailure::Spawn { source },
            }
        })
    }
}

pub struct DaemonStart<'a> {
    access: &'a DaemonAccess,
    command: &'a DaemonCommand,
}

impl<'a> DaemonStart<'a> {
    pub const LOCK_TIMEOUT: Duration = Duration::from_secs(40);
    const RETRY_INTERVAL: Duration = Duration::from_millis(100);

    #[must_use]
    pub const fn new(access: &'a DaemonAccess, command: &'a DaemonCommand) -> Self {
        Self { access, command }
    }

    pub async fn run(&self) -> Result<(u32, bool), ConnectFailure> {
        match DaemonHostClient::connect(self.access).await {
            Ok(host) => return Ok((host.description().pid, false)),
            Err(
                ConnectFailure::Absent { .. }
                | ConnectFailure::Shutdown { .. }
                | ConnectFailure::ClosedPort { .. },
            ) => {}
            Err(failure) => return Err(failure),
        }

        let lock = self.access.start_lock();
        let guard = lock
            .acquire(Self::LOCK_TIMEOUT)
            .await
            .map_err(|source| ConnectFailure::StartLock {
                path: lock.path().to_owned(),
                source,
            })?
            .ok_or(ConnectFailure::StartLockTimeout {
                port: self.access.port,
            })?;
        let result = self.run_exclusive().await;

        let _ = guard.remove();

        result
    }

    /// `ClosedPort` retries until `DaemonProcess::START_TIMEOUT`, because a daemon with the run lock may be starting or
    /// stopping.
    async fn run_exclusive(&self) -> Result<(u32, bool), ConnectFailure> {
        let deadline = Instant::now() + DaemonProcess::START_TIMEOUT;

        loop {
            match DaemonHostClient::connect(self.access).await {
                Ok(host) => return Ok((host.description().pid, false)),
                Err(ConnectFailure::Absent { .. } | ConnectFailure::Shutdown { .. }) => break,
                Err(ConnectFailure::ClosedPort { .. }) if Instant::now() < deadline => {
                    tokio::time::sleep(Self::RETRY_INTERVAL).await;
                }
                Err(failure) => return Err(failure),
            }
        }

        let launch = self.command.start(self.access).await?;

        match DaemonHostClient::connect(self.access).await {
            Ok(host) => Ok((host.description().pid, true)),
            Err(ConnectFailure::Absent { .. } | ConnectFailure::ClosedPort { .. }) => {
                Err(match launch.block {
                    Some(block) => ConnectFailure::Block(block),
                    None if launch.is_unresponsive => ConnectFailure::Unresponsive {
                        program: self.command.program().to_owned(),
                        log: launch.log,
                    },
                    None => ConnectFailure::Exit { log: launch.log },
                })
            }
            // The new daemon couldn't bind the port; the program on it closes connections without an acknowledgement.
            Err(ConnectFailure::Shutdown { port }) if launch.port.is_none() => {
                Err(ConnectFailure::NotDaemon { port })
            }
            Err(failure) => Err(failure),
        }
    }
}
