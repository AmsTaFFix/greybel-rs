use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{self, Write as _};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use duplex_scheduler::TokioScheduler;
use duplex_transport::PreparedTransport;
use futures_util::future::LocalBoxFuture;
use greybel_data_manager::DataManager;
use greybel_toolchain::{ReleaseFeed, ReleaseVersion, ToolchainStore};
use tokio::net::TcpSocket;

use super::block::ProgramBlock;
use super::driver::{NativeDriver, NativeTransport};
use super::launch::{DaemonLaunch, DaemonProcess};
use super::locator::ProgramLocator;
use super::lock::LockGuard;
use super::port_listener::PortListener;
use super::process::ProgramProcess;
use super::run::DaemonRun;
use crate::protocol::host::UpdateFailure;
use crate::protocol::server::{
    DaemonInfo, StartFailure, TaskDescription, ToolchainFailure, ToolchainInfo,
    ToolchainLookupFailure, ToolchainRequest,
};
use crate::{
    ConnectionPolicy, Daemon, DaemonAccess, DaemonReplacement, Platform, ProgramInstance,
    ProgramLauncher, ProgramLocation, ServiceLink, ToolchainInstallMode, ToolchainProvider,
    UnavailableFeature, UpdateTarget,
};

#[derive(Debug, Clone)]
pub struct NativeOptions {
    pub access: DaemonAccess,
    pub idle_timeout: Option<Duration>,
    pub toolchains: Option<ToolchainStore>,
    pub version: String,
}

impl NativeOptions {
    #[must_use]
    pub fn new(
        access: DaemonAccess,
        idle_timeout: Option<Duration>,
        toolchain_folder: Option<PathBuf>,
        version: &str,
    ) -> Self {
        Self {
            access,
            idle_timeout,
            toolchains: Self::create_store(toolchain_folder),
            version: version.to_owned(),
        }
    }

    #[must_use]
    pub fn create_store(folder: Option<PathBuf>) -> Option<ToolchainStore> {
        let user_agent = format!("greybel/{}", ReleaseVersion::CURRENT);

        folder
            .or_else(|| DataManager::locate().map(|manager| manager.toolchains_folder()))
            .map(|folder| ToolchainStore::new(folder, ReleaseFeed::new(), &user_agent))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("port {port} can't be used: {source}")]
    Bind {
        port: u16,
        #[source]
        source: io::Error,
    },
    #[error("{0}")]
    Output(#[source] io::Error),
    #[error("the run lock {} can't be taken: {source}", path.display())]
    RunLock {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the run lock {} can't be removed: {source}", path.display())]
    RunLockRemoval {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "another greybel-daemon{} already runs on port {port}",
        .pid.map(|pid| format!(" (PID {pid})")).unwrap_or_default()
    )]
    Duplicate { port: u16, pid: Option<u32> },
    #[error("the token file {} can't be written: {source}", path.display())]
    Token {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

pub struct NativeDaemon {
    locator: ProgramLocator,
    token: String,
    version: String,
    scheduler: TokioScheduler,
    access: DaemonAccess,
    idle_timeout: Option<Duration>,
    port: PortListener,
    run_lock: RefCell<Option<LockGuard>>,
    run: DaemonRun,
}

impl NativeDaemon {
    /// Tokio's default for [`tokio::net::TcpListener::bind`].
    const BACKLOG: u32 = 1024;
    const RUN_LOCK_INTERVAL: Duration = Duration::from_millis(20);
    /// Lock readers acquire the run lock briefly.
    const RUN_LOCK_TIMEOUT: Duration = Duration::from_millis(500);
    /// `start` blocks the daemon after it takes the run lock, `loop` after it listens; release builds ignore it.
    #[cfg(debug_assertions)]
    const TEST_BLOCK_VARIABLE: &str = "GREYBEL_TEST_DAEMON_BLOCK";

    pub async fn serve(options: NativeOptions) -> Result<(), ServeError> {
        // Daemons of a port take turns with the run lock: on Linux, sockets with SO_REUSEADDR bind the same port until
        // one listens, and a daemon that then can't listen would have replaced the token of the one that does.
        let mut run_lock = Self::lock_run(&options.access)?;
        let run = DaemonRun {
            pid: std::process::id(),
            port: options.access.port,
            toolchain: options.version.clone(),
            toolchain_folder: options
                .toolchains
                .as_ref()
                .map(|store| store.folder().to_owned()),
            start_unix_millis: Self::read_unix_millis(),
        };

        if let Some(run_lock) = &mut run_lock {
            Self::write_run(run_lock, &options.access, &run)?;
        }

        Self::block_for_test("start");

        let socket = Self::bind(options.access.port)?;
        let port = socket.local_addr().map_err(ServeError::Output)?.port();
        // The token file exists before the port accepts connections, so a client that connects can read it.
        let token = options
            .access
            .write_token()
            .map_err(|source| ServeError::Token {
                path: options.access.token_file.clone(),
                source,
            })?;
        let listener = socket
            .listen(Self::BACKLOG)
            .map_err(|source| ServeError::Bind { port, source })?;

        let (port_listener, accept_loop) = PortListener::new(listener, port);
        let locator = ProgramLocator::new(options.toolchains);
        // Locks the version the daemon is from against removal by other daemons while it serves.
        let _version_lease = locator.acquire_lease(&options.version);
        let daemon = Daemon::new(
            Self {
                locator,
                token,
                version: options.version.clone(),
                scheduler: TokioScheduler::new(),
                access: DaemonAccess {
                    port,
                    token_file: options.access.token_file.clone(),
                },
                idle_timeout: options.idle_timeout,
                port: port_listener,
                run_lock: RefCell::new(run_lock),
                run,
            },
            options.idle_timeout,
        );
        let mut stdout = io::stdout();

        daemon.platform().locator.prune(vec![options.version]).await;

        writeln!(stdout, "{port}")
            .and_then(|()| stdout.flush())
            .map_err(ServeError::Output)?;

        Self::block_for_test("loop");

        tokio::select! {
            () = accept_loop.run(Rc::clone(&daemon)) => {}
            () = daemon.run() => {}
        }

        let platform = daemon.platform();
        let token_result = platform.access.remove_own_token(&platform.token);
        let run_lock = platform.run_lock.borrow_mut().take();
        let lock_result = run_lock.map_or(Ok(()), LockGuard::remove);

        token_result.map_err(|source| ServeError::Token {
            path: platform.access.token_file.clone(),
            source,
        })?;

        lock_result.map_err(|source| ServeError::RunLockRemoval {
            path: platform.access.run_lock().path().to_owned(),
            source,
        })
    }

    fn relock_run(&self) -> Result<(), ServeError> {
        let mut run_lock = Self::lock_run(&self.access)?;

        if let Some(run_lock) = &mut run_lock {
            Self::write_run(run_lock, &self.access, &self.run)?;
        }

        *self.run_lock.borrow_mut() = run_lock;

        Ok(())
    }

    fn write_run(
        run_lock: &mut LockGuard,
        access: &DaemonAccess,
        run: &DaemonRun,
    ) -> Result<(), ServeError> {
        run_lock
            .write(&run.to_text())
            .map_err(|source| ServeError::RunLock {
                path: access.run_lock().path().to_owned(),
                source,
            })
    }

    fn lock_run(access: &DaemonAccess) -> Result<Option<LockGuard>, ServeError> {
        if access.port == 0 {
            return Ok(None);
        }

        let lock = access.run_lock();
        let deadline = Instant::now() + Self::RUN_LOCK_TIMEOUT;

        loop {
            match lock.try_acquire() {
                Ok(Some(guard)) => return Ok(Some(guard)),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Self::RUN_LOCK_INTERVAL);
                }
                Ok(None) => {
                    return Err(ServeError::Duplicate {
                        port: access.port,
                        pid: DaemonRun::find(&lock).ok().flatten().map(|run| run.pid),
                    });
                }
                Err(source) => {
                    return Err(ServeError::RunLock {
                        path: lock.path().to_owned(),
                        source,
                    });
                }
            }
        }
    }

    #[cfg_attr(not(debug_assertions), expect(unused_variables))]
    fn block_for_test(stage: &str) {
        #[cfg(debug_assertions)]
        if std::env::var_os(Self::TEST_BLOCK_VARIABLE).is_some_and(|value| value == stage) {
            loop {
                std::thread::park();
            }
        }
    }

    fn read_unix_millis() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| {
                u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
            })
    }

    /// Matches `TcpListener::bind`'s socket setup, but defers `listen`.
    fn bind(port: u16) -> Result<TcpSocket, ServeError> {
        let bind_failure = |source| ServeError::Bind { port, source };
        let socket = TcpSocket::new_v4().map_err(bind_failure)?;

        #[cfg(unix)]
        socket.set_reuseaddr(true).map_err(bind_failure)?;
        socket
            .bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
            .map_err(bind_failure)?;

        Ok(socket)
    }
}

impl Platform for NativeDaemon {
    type Driver = NativeDriver;

    fn scheduler(&self) -> TokioScheduler {
        self.scheduler.clone()
    }

    fn now(&self) -> u64 {
        Self::read_unix_millis()
    }

    fn connection_policy(&self) -> &dyn ConnectionPolicy {
        self
    }

    fn launcher(&self) -> &dyn ProgramLauncher<Driver = NativeDriver> {
        self
    }

    fn toolchains(&self) -> Result<&dyn ToolchainProvider, UnavailableFeature> {
        Ok(self)
    }

    fn replacement(&self) -> Result<&dyn DaemonReplacement, UnavailableFeature> {
        Ok(self)
    }

    fn close_listener(&self) -> LocalBoxFuture<'_, ()> {
        Box::pin(self.port.release())
    }
}

impl ConnectionPolicy for NativeDaemon {
    fn authorizes(&self, token: &str) -> bool {
        self.token == token
    }

    fn info(&self) -> DaemonInfo {
        DaemonInfo {
            version: self.version.clone(),
            pid: std::process::id(),
            program_path: std::env::current_exe()
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
            toolchain_folder: self
                .locator
                .toolchain_folder()
                .map(|folder| folder.display().to_string()),
        }
    }
}

impl ProgramLauncher for NativeDaemon {
    type Driver = NativeDriver;

    fn locate<'a>(
        &'a self,
        task: &'a TaskDescription,
    ) -> LocalBoxFuture<'a, Result<ProgramLocation, StartFailure>> {
        Box::pin(async move {
            let own_version = ToolchainRequest {
                version: self.version.clone(),
                requirement: None,
            };

            let toolchain = self
                .locator
                .locate_toolchain(
                    task.toolchain.as_ref().unwrap_or(&own_version),
                    ToolchainInstallMode::Install,
                )
                .await?;

            ProgramLocator::find_program(&toolchain, task.program)
        })
    }

    fn launch(
        &self,
        task: u64,
        program: &ProgramLocation,
        description: &TaskDescription,
        _services: &[ServiceLink],
    ) -> Result<ProgramInstance<NativeDriver>, StartFailure> {
        let folder = description.folder.as_deref().map(Path::new);

        if let Some(folder) = folder
            && !folder.is_dir()
        {
            return Err(StartFailure::MissingFolder {
                folder: folder.display().to_string(),
            });
        }

        let lease = program
            .toolchain_version
            .as_deref()
            .and_then(|version| self.locator.acquire_lease(version));
        let mut instance =
            ProgramProcess::start(&program.path, &description.arguments, folder, task).map_err(
                |error| StartFailure::Spawn {
                    message: ProgramBlock::describe_spawn_error(&program.path, &error),
                },
            )?;
        let start = instance.start;

        instance.start = Box::new(move || {
            let end = start();

            Box::pin(async move {
                let end = end.await;

                drop(lease);

                end
            })
        });

        Ok(instance)
    }

    fn connect_service<'a>(
        &'a self,
        _task: u64,
        endpoint: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<PreparedTransport<NativeDriver>, String>> {
        Box::pin(async move {
            let endpoint = endpoint.ok_or("the service reported no endpoint")?;
            let stream = tokio::net::TcpStream::connect(endpoint.trim())
                .await
                .map_err(|error| format!("{endpoint} can't be reached: {error}"))?;

            NativeTransport::prepare_tcp(stream).map_err(|error| error.to_string())
        })
    }
}

impl ToolchainProvider for NativeDaemon {
    fn list(&self) -> LocalBoxFuture<'_, Vec<ToolchainInfo>> {
        Box::pin(self.locator.list())
    }

    fn locate<'a>(
        &'a self,
        toolchain: &'a ToolchainRequest,
        install_mode: ToolchainInstallMode,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainLookupFailure>> {
        Box::pin(async move {
            let toolchain = self
                .locator
                .locate_toolchain(toolchain, install_mode)
                .await?;

            Ok(ToolchainInfo {
                version: toolchain.version,
                folder: toolchain.folder.display().to_string(),
                last_use: 0,
            })
        })
    }

    fn remove<'a>(
        &'a self,
        version: &'a str,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainFailure>> {
        Box::pin(self.locator.remove(version))
    }

    fn prune(&self, versions_in_use: Vec<String>) -> LocalBoxFuture<'_, ()> {
        Box::pin(self.locator.prune(versions_in_use))
    }
}

impl DaemonReplacement for NativeDaemon {
    fn resolve<'a>(
        &'a self,
        version: Option<&'a str>,
        requirement: Option<&'a str>,
    ) -> LocalBoxFuture<'a, Result<UpdateTarget, UpdateFailure>> {
        Box::pin(async move {
            let target_version = self
                .locator
                .resolve_update_version(version, requirement)
                .await?;

            if target_version == self.version {
                let program =
                    std::env::current_exe().map_err(|error| UpdateFailure::Unavailable {
                        message: format!("the daemon's own program is unknown: {error}"),
                    })?;

                return Ok(UpdateTarget {
                    version: target_version,
                    program,
                });
            }

            self.locator.install_daemon(&target_version).await
        })
    }

    fn replace<'a>(
        &'a self,
        target: &'a UpdateTarget,
    ) -> LocalBoxFuture<'a, Result<u32, UpdateFailure>> {
        Box::pin(async move {
            let arguments: Vec<OsString> = self
                .locator
                .toolchain_folder()
                .map(|folder| {
                    vec![
                        OsString::from("--toolchains"),
                        folder.as_os_str().to_owned(),
                    ]
                })
                .unwrap_or_default();
            let process = DaemonProcess::new(
                &target.program,
                arguments,
                self.idle_timeout.unwrap_or(Duration::ZERO),
            );

            // Clients wait for the start lock and then connect to the replacement, which takes the run lock.
            let start_lock = self.access.start_lock().try_acquire().ok().flatten();

            self.port.release().await;
            drop(self.run_lock.borrow_mut().take());

            let launch = process.start(&self.access).await;

            if let Some(start_lock) = start_lock {
                let _ = start_lock.remove();
            }

            let failure = match launch {
                Ok(DaemonLaunch {
                    port: Some(_),
                    pid: Some(pid),
                    ..
                }) => return Ok(pid),
                Ok(DaemonLaunch {
                    block: Some(block), ..
                }) => block.to_string(),
                Ok(DaemonLaunch {
                    port: Some(_),
                    pid: None,
                    log,
                    ..
                }) => format!(
                    "greybel {} exited immediately after listening; see {}",
                    target.version,
                    log.display()
                ),
                Ok(DaemonLaunch { log, .. }) => {
                    format!(
                        "greybel {} didn't start; see {}",
                        target.version,
                        log.display()
                    )
                }
                Err(error) => format!(
                    "{} can't start: {}",
                    target.program.display(),
                    ProgramBlock::describe_spawn_error(&target.program, &error)
                ),
            };

            let rebind_result = match self.relock_run() {
                Ok(()) => match self.access.store_token(&self.token) {
                    Ok(()) => self.port.bind().await,
                    Err(error) => Err(error),
                },
                Err(error) => Err(io::Error::other(error.to_string())),
            };

            match rebind_result {
                Ok(()) => Err(UpdateFailure::Replacement { message: failure }),
                Err(error) => Err(UpdateFailure::Replacement {
                    message: format!("{failure}; the daemon stops: {error}"),
                }),
            }
        })
    }
}
