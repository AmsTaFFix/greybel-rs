mod list_entry;
mod protocol;
mod store;

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client::Client;
use duplex_core::{ErrorCode, Protocol};
use greybel_daemon_client::{
    Acknowledgement, ConnectFailure, DaemonClient, DaemonCommand, OpenFailure, ProgramLauncher,
    RequestFailure,
};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{
    ChannelRole, Program, RelayChannel, ServiceFailure, ServiceInfo, ServiceKey, ServiceParameter,
    ServiceScope, ServiceUse, TaskDescription, TaskKind,
};
use protocol::admin::{Admin, Reset, ResetFailure, WorldHost};
use protocol::world::World;
use store::WorldStoreConnection;
use tokio::time::timeout;

use crate::bindings::world_list::WorldListEntry;

pub const DEFAULT_IDLE_TIMEOUT: Duration =
    Duration::from_secs(protocol::world::DEFAULT_IDLE_TIMEOUT_SECONDS as u64);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);
const ENDPOINT_ARGUMENT: &str = "--world";
const SERVICE_NAME: &str = "world";

#[derive(Clone, Debug)]
pub struct WorldServerCommand {
    arguments: Vec<String>,
    worlds: Option<PathBuf>,
}

impl WorldServerCommand {
    #[must_use]
    pub fn new(arguments: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            arguments: arguments.into_iter().map(Into::into).collect(),
            worlds: None,
        }
    }

    #[must_use]
    pub fn with_worlds(mut self, worlds: Option<PathBuf>) -> Self {
        self.worlds = worlds;

        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum WorldServiceFailure {
    #[error("the daemon can't be used: {0}")]
    Daemon(#[from] ConnectFailure),
    #[error("the world server of seed \"{seed}\" couldn't start: {message}")]
    Start { seed: String, message: String },
    #[error("the world server at {address} runs seed \"{seed}\"")]
    Seed { address: String, seed: String },
    #[error("the world server at {address}: {failure}")]
    Incompatible {
        address: String,
        failure: OpenFailure,
    },
    #[error("the world server at {address} doesn't respond")]
    Unresponsive { address: String },
    #[error(
        "the world server of seed \"{seed}\" stores its world in a database, which a reset would overwrite"
    )]
    Persistent { seed: String },
    #[error(
        "the world server of seed \"{seed}\" is running; stop it before deleting the saved world"
    )]
    WorldServerActive { seed: String },
    #[error("there is no saved world of seed \"{seed}\"")]
    Absent { seed: String },
    #[error("another world server uses the saved world of seed \"{seed}\"")]
    Busy { seed: String },
    #[error("the saved worlds can't be managed: {message}")]
    Store { message: String },
}

#[derive(Clone, Copy, Debug)]
pub struct WorldSize {
    bytes: u64,
}

impl WorldSize {
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self { bytes }
    }
}

impl fmt::Display for WorldSize {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];

        if self.bytes < 1024 {
            return write!(formatter, "{} B", self.bytes);
        }

        let mut value = self.bytes;
        let mut remainder = 0;
        let mut unit = 0;

        while value >= 1024 && unit < UNITS.len() - 1 {
            remainder = value % 1024;
            value /= 1024;
            unit += 1;
        }

        let mut tenths = (remainder * 10 + 512) / 1024;

        if tenths == 10 {
            value += 1;
            tenths = 0;
        }

        if tenths == 0 {
            write!(formatter, "{value} {}", UNITS[unit])
        } else {
            write!(formatter, "{value}.{tenths} {}", UNITS[unit])
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorldDescription {
    pub world: WorldListEntry,
    pub is_active: bool,
}

#[derive(Clone, Debug)]
pub struct WorldService {
    access: DaemonAccess,
    daemon: DaemonCommand,
    server: WorldServerCommand,
    idle_timeout: Duration,
}

impl WorldService {
    #[must_use]
    pub const fn new(
        access: DaemonAccess,
        daemon: DaemonCommand,
        server: WorldServerCommand,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            access,
            daemon,
            server,
            idle_timeout,
        }
    }

    #[must_use]
    pub fn create_service_use(&self, seed: &str) -> ServiceUse {
        ServiceUse {
            key: self.create_service_key(seed),
            task: self.create_task_description(seed, Some(self.idle_timeout), false),
            channel: World::CHANNEL_ID,
            endpoint_argument: Some(ENDPOINT_ARGUMENT.to_owned()),
            scope: ServiceScope::Shared,
        }
    }

    #[must_use]
    pub fn create_private_service_use(&self, seed: &str) -> ServiceUse {
        ServiceUse {
            key: self.create_service_key(seed),
            task: self.create_task_description(seed, None, true),
            channel: World::CHANNEL_ID,
            endpoint_argument: Some(ENDPOINT_ARGUMENT.to_owned()),
            scope: ServiceScope::Task,
        }
    }

    pub async fn resolve_endpoint(&self, seed: &str) -> Result<String, WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        self.start(&client, seed)
            .await?
            .endpoint
            .ok_or_else(|| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: "it reported no endpoint".to_owned(),
            })
    }

    async fn start(
        &self,
        client: &DaemonClient,
        seed: &str,
    ) -> Result<ServiceInfo, WorldServiceFailure> {
        client
            .ensure_service(
                &self.create_service_key(seed),
                self.create_task_description(seed, Some(self.idle_timeout), false),
            )
            .await
            .map_err(|failure| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: failure.to_string(),
            })
    }

    #[must_use]
    pub const fn daemon(&self) -> (&DaemonAccess, &DaemonCommand) {
        (&self.access, &self.daemon)
    }

    pub async fn list(&self) -> Result<Vec<WorldDescription>, WorldServiceFailure> {
        let worlds = self.open_store().await?.list().await?;
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        let mut descriptions = Vec::with_capacity(worlds.len());

        for world in worlds {
            let is_active = self.is_active(&client, &world.seed).await?;

            descriptions.push(WorldDescription { world, is_active });
        }

        Ok(descriptions)
    }

    pub async fn delete(
        &self,
        seed: &str,
        stop: bool,
    ) -> Result<WorldListEntry, WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;
        let key = self.create_service_key(seed);
        let is_active = self.is_active(&client, seed).await?;

        if is_active && !stop {
            return Err(WorldServiceFailure::WorldServerActive {
                seed: seed.to_owned(),
            });
        }

        if is_active {
            client
                .stop_service(&key)
                .await
                .map_err(|failure| WorldServiceFailure::Store {
                    message: failure.to_string(),
                })?;
        }

        self.open_store().await?.delete(seed).await
    }

    pub async fn reset(&self, seed: &str) -> Result<(), WorldServiceFailure> {
        let client = DaemonClient::connect_or_start(&self.access, &self.daemon).await?;

        let address = self
            .start(&client, seed)
            .await?
            .endpoint
            .unwrap_or_default();

        client
            .connect_service(
                &self.create_service_key(seed),
                &[RelayChannel {
                    channel: <WorldHost as Protocol>::CHANNEL_ID,
                    program_role: ChannelRole::Provider,
                }],
            )
            .await
            .map_err(|failure| WorldServiceFailure::Start {
                seed: seed.to_owned(),
                message: failure.to_string(),
            })?;

        let admin = Client::<Admin, _>::new(client.transport(), ChannelOptions::default())
            .connect()
            .map_err(|_| WorldServiceFailure::Unresponsive {
                address: address.clone(),
            })?;

        Self::await_response(&address, Acknowledgement::receive(&admin)).await?;

        let reset = admin
            .send(&Reset {})
            .map_err(|_| WorldServiceFailure::Unresponsive {
                address: address.clone(),
            })?;

        match reset.await {
            Ok(_) => Ok(()),
            Err(duplex_transport::Error::Failure(ResetFailure::Persistent)) => {
                Err(WorldServiceFailure::Persistent {
                    seed: seed.to_owned(),
                })
            }
            Err(_) => Err(WorldServiceFailure::Unresponsive { address }),
        }
    }

    /// The VS Code extension names its world servers the same way, so both share one per seed and folder.
    fn create_service_key(&self, seed: &str) -> ServiceKey {
        let mut parameters = vec![ServiceParameter::Text {
            value: seed.to_owned(),
        }];

        if let Some(worlds) = &self.server.worlds {
            parameters.push(ServiceParameter::Folder {
                path: worlds.display().to_string(),
            });
        }

        ServiceKey {
            name: SERVICE_NAME.to_owned(),
            parameters,
        }
    }

    async fn is_active(
        &self,
        client: &DaemonClient,
        seed: &str,
    ) -> Result<bool, WorldServiceFailure> {
        match client.find_service(&self.create_service_key(seed)).await {
            Ok(_) => Ok(true),
            Err(RequestFailure::Refusal(ServiceFailure::UnknownService)) => Ok(false),
            Err(failure) => Err(WorldServiceFailure::Store {
                message: failure.to_string(),
            }),
        }
    }

    async fn open_store(&self) -> Result<WorldStoreConnection, WorldServiceFailure> {
        let mut arguments = self.server.arguments.clone();

        arguments.push("store".to_owned());

        if let Some(worlds) = &self.server.worlds {
            arguments.extend(["--worlds".to_owned(), worlds.display().to_string()]);
        }

        WorldStoreConnection::open(
            &ProgramLauncher::new(self.access.clone(), self.daemon.clone()),
            arguments,
        )
        .await
    }

    fn create_task_description(
        &self,
        seed: &str,
        idle_timeout: Option<Duration>,
        is_private: bool,
    ) -> TaskDescription {
        let mut arguments = self.server.arguments.clone();

        arguments.extend([
            "--port".to_owned(),
            "0".to_owned(),
            "--seed".to_owned(),
            seed.to_owned(),
            "--idle-timeout".to_owned(),
            idle_timeout
                .map_or(0, |timeout| timeout.as_secs())
                .to_string(),
        ]);

        if is_private {
            arguments.push("--memory".to_owned());
        } else if let Some(worlds) = &self.server.worlds {
            arguments.extend(["--worlds".to_owned(), worlds.display().to_string()]);
        }

        TaskDescription {
            program: Program::WorldServer,
            arguments,
            folder: None,
            toolchain: self.daemon.toolchain_request(),
            kind: TaskKind::World,
            title: if is_private {
                format!("Own world of seed \"{seed}\"")
            } else {
                format!("World of seed \"{seed}\"")
            },
            detached: true,
        }
    }

    async fn await_response<T>(
        address: &str,
        handshake: impl Future<Output = Result<T, OpenFailure>>,
    ) -> Result<T, WorldServiceFailure> {
        match timeout(RESPONSE_TIMEOUT, handshake).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(
                failure @ OpenFailure {
                    code: ErrorCode::VersionMismatch | ErrorCode::UnsupportedVersion,
                    ..
                },
            )) => Err(WorldServiceFailure::Incompatible {
                address: address.to_owned(),
                failure,
            }),
            Ok(Err(_)) | Err(_) => Err(WorldServiceFailure::Unresponsive {
                address: address.to_owned(),
            }),
        }
    }
}
