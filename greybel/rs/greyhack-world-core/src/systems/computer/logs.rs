use std::rc::Rc;

use greyhack_behaviour::{
    FileData, FileKind, LogAction, LogEntry, PermissionSet, ROOT_USER, SYSTEM_LOG_FOLDER,
    SYSTEM_LOG_FOLDER_PERMISSIONS, SYSTEM_LOG_NAME, SYSTEM_LOG_PERMISSIONS, SystemLog,
    derive_player_net_id, derive_template_timestamp, derive_token_trace, format_date, is_device,
};
use greyhack_world_modules::Dep;

use crate::systems::{FileChangeService, FileLookup, NetworkTopology};
use crate::{ComputerId, Node, NodeDraft, Result, WorldRef};

/// Grey Hack `PlayerUtils.WriteLog` parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogWrite<'a> {
    pub action: LogAction,
    /// Grey Hack `origIp`.
    pub ip: &'a str,
    pub port: u16,
    /// Grey Hack `nombreFile`.
    pub file: &'a str,
    /// Grey Hack `bounceIp`.
    pub bounce_ip: &'a str,
}

impl LogService {
    /// Grey Hack `GreyInterpreter.GetPlayerID`.
    #[must_use]
    pub fn player_net_id(&self) -> String {
        derive_player_net_id(self.world.seed())
    }

    /// The pre-game-over passive trace (`Database.GetPlayerTokenTrace`).
    #[must_use]
    pub fn token_trace(&self) -> String {
        derive_token_trace(self.world.seed(), 0)
    }

    /// Creating the log sets `/` and `/var` to `drwxr-xr-x` (`PlayerUtils.WriteLog`).
    pub async fn write_log(&self, computer: ComputerId, write: &LogWrite<'_>) -> Result<()> {
        let Some(root) = self.lookup.find_root(computer).await? else {
            return Ok(());
        };
        let var = match self
            .lookup
            .find_folder(computer, SYSTEM_LOG_FOLDER, true)
            .await?
        {
            Some(var) => var,
            None => self.create_log_folder(&root).await?,
        };
        let current = self
            .lookup
            .find_child(&var, SYSTEM_LOG_NAME)
            .await?
            .filter(|node| {
                node.data()
                    .is_some_and(|data| data.kind == FileKind::SystemLog)
            });
        let mut log = match current {
            Some(log) => log,
            None => {
                self.changes
                    .set_permissions(
                        &[&root, &var],
                        PermissionSet::parse(SYSTEM_LOG_FOLDER_PERMISSIONS)
                            .expect("valid permissions"),
                    )
                    .await?;

                let mut data = FileData::from_binary_size(FileData::calculate_binary_size(
                    SYSTEM_LOG_NAME,
                    false,
                ));

                data.kind = FileKind::SystemLog;

                let draft = NodeDraft::new_file(
                    SYSTEM_LOG_NAME,
                    ROOT_USER,
                    PermissionSet::parse(SYSTEM_LOG_PERMISSIONS).expect("valid permissions"),
                    data,
                );

                self.changes.add_node(&var, &draft).await?
            }
        };
        let data = log.data_mut().expect("the log is a file");
        let mut system_log = SystemLog::parse(&data.content).unwrap_or_default();

        system_log.add(LogEntry {
            action: write.action,
            ip: write.ip.to_owned(),
            fecha: format_date(self.world.time_seconds()),
            puerto: i64::from(write.port),
            file: write.file.to_owned(),
            bounce_ip: write.bounce_ip.to_owned(),
            player_net_id: self.player_net_id(),
            tutorial: false,
            token_trace: self.traces.read_player_token_trace(&self.world).await?,
        });
        data.set_content(&system_log.to_json());
        log.timestamp = self.world.time_seconds();

        self.changes.save_node(&log).await
    }

    /// Grey Hack `PlayerUtils.ConnectToService`, `MetaExploitIntrinsics.net_use`.
    pub async fn write_open_log(&self, target: ComputerId, origin: &str, port: u16) -> Result<()> {
        self.write_log(
            target,
            &LogWrite {
                action: LogAction::Open,
                ip: origin,
                port,
                file: "",
                bounce_ip: "",
            },
        )
        .await
    }

    /// Dated from its parent (`Fichero.InitializeTimestamp`).
    async fn create_log_folder(&self, root: &Node) -> Result<Node> {
        let draft = NodeDraft::new_folder(
            "var",
            ROOT_USER,
            PermissionSet::parse(SYSTEM_LOG_FOLDER_PERMISSIONS).expect("valid permissions"),
        );
        let mut var = self.changes.add_node(root, &draft).await?;

        if root.timestamp != 0 {
            var.timestamp = derive_template_timestamp(root.timestamp, "var");
            self.changes.save_node(&var).await?;
        }

        Ok(var)
    }

    /// Grey Hack `PlayerUtils.UpdateBounceLog`.
    pub async fn write_bounce_logs(
        &self,
        prev_ip: &str,
        port: u16,
        orig: ComputerId,
        bounce: ComputerId,
    ) -> Result<()> {
        let (Some(orig_row), Some(_)) = (
            self.topology.find_computer(orig).await?,
            self.topology.find_computer(bounce).await?,
        ) else {
            return Ok(());
        };
        let orig_public = self.topology.read_public_ip(orig).await?;
        let bounce_public = self.topology.read_public_ip(bounce).await?;

        self.write_log(
            bounce,
            &LogWrite {
                action: LogAction::Shell,
                ip: &orig_public,
                port,
                file: "",
                bounce_ip: "",
            },
        )
        .await?;
        self.write_log(
            orig,
            &LogWrite {
                action: LogAction::Bounce,
                ip: prev_ip,
                port: 0,
                file: "",
                bounce_ip: &bounce_public,
            },
        )
        .await?;

        // `Computer.GetRouter` of a router or switch is the device itself.
        let router = if orig_row.router.is_none() && is_device(orig_row.kind) {
            Some(orig)
        } else {
            self.topology
                .find_router_of(orig)
                .await?
                .map(|router| router.id.computer())
        };

        if let Some(router) = router {
            self.write_log(
                router,
                &LogWrite {
                    action: LogAction::Bounce,
                    ip: &orig_row.local_ip,
                    port: 0,
                    file: "",
                    bounce_ip: &bounce_public,
                },
            )
            .await?;
        }

        Ok(())
    }
}

pub struct LogService {
    pub(crate) world: WorldRef,
    pub traces: Dep<dyn crate::PlayerTraceService>,
    pub(crate) changes: Dep<FileChangeService>,
    pub(crate) lookup: Dep<FileLookup>,
    pub(crate) topology: Dep<NetworkTopology>,
}

impl LogService {
    pub(crate) fn new(registry: &Rc<greyhack_world_modules::Registry>) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            traces: registry.request(),
            changes: registry.request(),
            lookup: registry.request(),
            topology: registry.request(),
        }
    }
}
