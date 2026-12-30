use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client::ClientChannel;
use duplex_core::ErrorCode;
use duplex_transport::Transport;
use greybel_daemon_server::protocol::client::{
    AttachFailure, AttachTask, Client, ConnectService, DaemonCredentials, DaemonInfo, DescribeTask,
    DetachTask, FindService, FindToolchain, ListTasks, ListToolchains, ListWorkspaces,
    OpenWorkspace, ProvideToolchain, RelayChannel, RemoveToolchain, ServiceConnectionFailure,
    ServiceFailure, ServiceInfo, ServiceKey, StartFailure, StartService, StartTask, StopService,
    StopTask, TaskDescription, TaskFailure, TaskInfo, TaskLookupFailure, TaskOverview,
    ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest, WatchTasks,
    Workspace,
};
use greybel_daemon_server::{
    DaemonAccess, DaemonProcess, DaemonRun, NativeDriver, NativeTransport, ProgramBlock,
};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::acknowledgement::{Acknowledgement, OpenFailure};
use crate::host::DaemonHostClient;
use crate::token::TokenHandshake;
use crate::{
    DaemonCommand, DaemonStart, DaemonToolchainError, DaemonUpdate, Incompatibility, UpdateRefusal,
};

const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum ConnectFailure {
    #[error("no daemon runs on port {port}")]
    Absent { port: u16 },
    #[error("{0}")]
    Incompatible(Incompatibility),
    #[error("{0}")]
    UpdateRefusal(UpdateRefusal),
    #[error(
        "port {port} is used by another program or another user's Greybel daemon; choose another port with --daemon-port or \
         GREYBEL_DAEMON_PORT, or with greybel.daemon.port in VS Code"
    )]
    NotDaemon { port: u16 },
    #[error("the daemon on port {port} couldn't be stopped: {error}")]
    Stop {
        port: u16,
        #[source]
        error: DaemonToolchainError,
    },
    #[error("the daemon on port {port} closed the connection during shutdown")]
    Shutdown { port: u16 },
    #[error(
        "greybel-daemon (PID {pid}) runs but doesn't accept connections on port {port}; the doctor's stop-daemon fix \
         stops it"
    )]
    ClosedPort { port: u16, pid: u32 },
    #[error(
        "greybel-daemon (PID {pid}) on port {port} stopped responding; the doctor's stop-daemon fix stops it"
    )]
    Stuck { port: u16, pid: u32 },
    #[error("the start lock {} can't be taken: {source}", path.display())]
    StartLock {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "another start of the daemon on port {port} didn't end within {} s",
        DaemonStart::LOCK_TIMEOUT.as_secs()
    )]
    StartLockTimeout { port: u16 },
    #[error("the daemon on port {port} refused the token of {}; another user's daemon may run there", token_file.display())]
    Denial {
        port: u16,
        token_file: std::path::PathBuf,
    },
    #[error("the daemon's token file {} can't be read: {source}", token_file.display())]
    Token {
        token_file: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("greybel {version}'s programs can't be installed: {message}")]
    Toolchain { version: String, message: String },
    #[error("the daemon couldn't start: {source}")]
    Spawn {
        #[source]
        source: std::io::Error,
    },
    #[error("the daemon couldn't start: {0}")]
    Block(ProgramBlock),
    #[error("the daemon stopped while starting; see {}", log.display())]
    Exit { log: std::path::PathBuf },
    #[error(
        "the daemon couldn't start: {} didn't respond within {} s and was stopped; see {}",
        program.display(),
        DaemonProcess::START_TIMEOUT.as_secs(),
        log.display()
    )]
    Unresponsive {
        program: std::path::PathBuf,
        log: std::path::PathBuf,
    },
}

impl ConnectFailure {
    pub(crate) fn from_refusal(access: &DaemonAccess) -> Self {
        match DaemonRun::find(&access.run_lock()) {
            Ok(Some(run)) => Self::ClosedPort {
                port: access.port,
                pid: run.pid,
            },
            _ => Self::Absent { port: access.port },
        }
    }

    pub(crate) fn from_closure(access: &DaemonAccess) -> Self {
        match DaemonRun::find(&access.run_lock()) {
            Ok(Some(run)) => Self::ClosedPort {
                port: access.port,
                pid: run.pid,
            },
            _ => Self::Shutdown { port: access.port },
        }
    }

    pub(crate) fn from_timeout(access: &DaemonAccess) -> Self {
        match DaemonRun::find(&access.run_lock()) {
            Ok(Some(run)) => Self::Stuck {
                port: access.port,
                pid: run.pid,
            },
            _ => Self::NotDaemon { port: access.port },
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RequestFailure<F: std::fmt::Debug> {
    #[error("the daemon refused the request: {0:?}")]
    Refusal(F),
    #[error("the connection to the daemon closed")]
    Connection,
}

#[derive(Clone)]
pub struct DaemonClient {
    channel: ClientChannel<Client, NativeDriver>,
    transport: Transport<NativeDriver>,
    info: DaemonInfo,
}

impl DaemonClient {
    pub async fn ensure_service(
        &self,
        key: &ServiceKey,
        task: TaskDescription,
    ) -> Result<ServiceInfo, RequestFailure<StartFailure>> {
        Self::await_response(self.channel.send(&StartService {
            key: key.clone(),
            task,
        }))
        .await
    }

    pub async fn connect_service(
        &self,
        key: &ServiceKey,
        relays: &[RelayChannel],
    ) -> Result<ServiceInfo, RequestFailure<ServiceConnectionFailure>> {
        Self::await_response(self.channel.send(&ConnectService {
            key: key.clone(),
            relays: relays.to_vec().into(),
        }))
        .await
    }

    pub async fn stop_service(
        &self,
        key: &ServiceKey,
    ) -> Result<TaskInfo, RequestFailure<ServiceFailure>> {
        Self::await_response(self.channel.send(&StopService { key: key.clone() })).await
    }

    pub async fn find_service(
        &self,
        key: &ServiceKey,
    ) -> Result<ServiceInfo, RequestFailure<ServiceFailure>> {
        Self::await_response(self.channel.send(&FindService { key: key.clone() })).await
    }

    pub async fn connect(access: &DaemonAccess) -> Result<Self, ConnectFailure> {
        let port = access.port;

        TokenHandshake::new(access)
            .open(
                || async move {
                    TcpStream::connect(("127.0.0.1", port))
                        .await
                        .map_err(|_| ConnectFailure::from_refusal(access))
                },
                |stream, token| Self::open(access, stream, token),
            )
            .await
    }

    async fn open(
        access: &DaemonAccess,
        stream: TcpStream,
        token: String,
    ) -> Result<Self, ConnectFailure> {
        let port = access.port;
        let owner =
            NativeTransport::prepare_tcp(stream).map_err(|_| ConnectFailure::NotDaemon { port })?;
        let channel =
            duplex_client::Client::<Client, _>::new(owner.transport(), ChannelOptions::default())
                .open(&DaemonCredentials { token })
                .map_err(|_| ConnectFailure::NotDaemon { port })?;
        let transport = owner
            .start()
            .map_err(|_| ConnectFailure::NotDaemon { port })?;
        let info = match timeout(RESPONSE_TIMEOUT, Acknowledgement::receive(&channel)).await {
            Ok(Ok(Some(info))) => info,
            Ok(Err(
                failure @ OpenFailure {
                    code: ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion,
                    ..
                },
            )) => {
                let version = match DaemonHostClient::connect(access).await {
                    Ok(host) => Some(host.description().version.clone()),
                    Err(ConnectFailure::Incompatible(incompatibility)) => incompatibility.version,
                    Err(_) => None,
                };

                return Err(ConnectFailure::Incompatible(Incompatibility {
                    port,
                    version,
                    failure,
                    is_update_automatic: false,
                }));
            }
            Ok(Err(OpenFailure {
                code: ErrorCode::ClosedChannel | ErrorCode::ConnectionLoss,
                ..
            })) => return Err(ConnectFailure::from_closure(access)),
            Ok(Err(OpenFailure {
                code: ErrorCode::Denial,
                ..
            })) => {
                return Err(ConnectFailure::Denial {
                    port,
                    token_file: access.token_file.clone(),
                });
            }
            Err(_) => return Err(ConnectFailure::from_timeout(access)),
            _ => return Err(ConnectFailure::NotDaemon { port }),
        };

        Ok(Self {
            channel,
            transport,
            info,
        })
    }

    pub async fn connect_or_start(
        access: &DaemonAccess,
        command: &DaemonCommand,
    ) -> Result<Self, ConnectFailure> {
        command.install_toolchain().await?;

        match Self::connect(access).await {
            Err(
                ConnectFailure::Absent { .. }
                | ConnectFailure::Shutdown { .. }
                | ConnectFailure::ClosedPort { .. },
            ) => {}
            Err(ConnectFailure::Incompatible(incompatibility)) => {
                return Self::update_and_connect(access, command, incompatibility).await;
            }
            result => return result,
        }

        DaemonStart::new(access, command).run().await?;

        match Self::connect(access).await {
            Err(ConnectFailure::Incompatible(incompatibility)) => {
                Self::update_and_connect(access, command, incompatibility).await
            }
            result => result,
        }
    }

    async fn update_and_connect(
        access: &DaemonAccess,
        command: &DaemonCommand,
        incompatibility: Incompatibility,
    ) -> Result<Self, ConnectFailure> {
        let Some(version) = command
            .automatic_update()
            .filter(|_| incompatibility.is_daemon_older())
        else {
            return Err(ConnectFailure::Incompatible(Incompatibility {
                is_update_automatic: command.automatic_update().is_some(),
                ..incompatibility
            }));
        };

        DaemonUpdate {
            version: Some(version),
            requirement: Some(&format!("^{version}")),
            force: false,
        }
        .run(access)
        .await?;

        Self::connect(access).await
    }

    #[must_use]
    pub const fn info(&self) -> &DaemonInfo {
        &self.info
    }

    #[must_use]
    pub const fn transport(&self) -> &Transport<NativeDriver> {
        &self.transport
    }

    #[must_use]
    pub const fn channel(&self) -> &ClientChannel<Client, NativeDriver> {
        &self.channel
    }

    pub async fn start_task(
        &self,
        start: &StartTask<'_>,
    ) -> Result<TaskInfo, RequestFailure<StartFailure>> {
        Self::await_response(self.channel.send(start)).await
    }

    pub async fn attach_task(&self, task: u64) -> Result<TaskInfo, RequestFailure<AttachFailure>> {
        Self::await_response(self.channel.send(&AttachTask { task })).await
    }

    pub async fn detach_task(&self, task: u64) -> Result<TaskInfo, RequestFailure<TaskFailure>> {
        Self::await_response(self.channel.send(&DetachTask { task })).await
    }

    pub async fn stop_task(&self, task: u64) -> Result<TaskInfo, RequestFailure<TaskFailure>> {
        Self::await_response(self.channel.send(&StopTask { task })).await
    }

    pub async fn list_tasks(
        &self,
    ) -> Result<Vec<TaskOverview>, RequestFailure<std::convert::Infallible>> {
        Self::await_response(self.channel.send(&ListTasks {})).await
    }

    pub async fn describe_task(
        &self,
        task: u64,
    ) -> Result<TaskInfo, RequestFailure<TaskLookupFailure>> {
        Self::await_response(self.channel.send(&DescribeTask { task })).await
    }

    pub fn watch_tasks(&self) {
        let _ = self.channel.send(&WatchTasks {});
    }

    pub fn open_workspace(&self, workspace: Workspace) {
        let _ = self.channel.send(&OpenWorkspace { workspace });
    }

    pub async fn list_workspaces(
        &self,
    ) -> Result<Vec<Workspace>, RequestFailure<std::convert::Infallible>> {
        Self::await_response(self.channel.send(&ListWorkspaces {})).await
    }

    pub async fn list_toolchains(
        &self,
    ) -> Result<Vec<ToolchainInfo>, RequestFailure<std::convert::Infallible>> {
        Self::await_response(self.channel.send(&ListToolchains {})).await
    }

    pub async fn provide_toolchain(
        &self,
        toolchain: &ToolchainRequest,
    ) -> Result<ToolchainInfo, RequestFailure<ToolchainLookupFailure>> {
        Self::await_response(self.channel.send(&ProvideToolchain {
            toolchain: toolchain.clone(),
        }))
        .await
    }

    pub async fn find_toolchain(
        &self,
        toolchain: &ToolchainRequest,
    ) -> Result<ToolchainInfo, RequestFailure<ToolchainLookupFailure>> {
        Self::await_response(self.channel.send(&FindToolchain {
            toolchain: toolchain.clone(),
        }))
        .await
    }

    pub async fn remove_toolchain(
        &self,
        version: &str,
    ) -> Result<ToolchainInfo, RequestFailure<ToolchainFailure>> {
        Self::await_response(self.channel.send(&RemoveToolchain {
            version: version.into(),
        }))
        .await
    }

    async fn await_response<T, F: std::fmt::Debug>(
        request: Result<
            impl Future<Output = Result<T, duplex_transport::Error<F>>>,
            duplex_transport::Error,
        >,
    ) -> Result<T, RequestFailure<F>> {
        match request.map_err(|_| RequestFailure::Connection)?.await {
            Ok(value) => Ok(value),
            Err(duplex_transport::Error::Failure(failure)) => Err(RequestFailure::Refusal(failure)),
            Err(_) => Err(RequestFailure::Connection),
        }
    }
}
