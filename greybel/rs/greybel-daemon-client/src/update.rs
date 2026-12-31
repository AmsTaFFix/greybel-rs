use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::admin::UpdateResult;

use crate::{
    ConnectFailure, DaemonHostClient, DaemonToolchain, RequestFailure, UpdateObstacle,
    UpdateRefusal,
};

#[derive(Debug, Clone, Copy)]
pub struct DaemonUpdate<'a> {
    /// The newest release when omitted.
    pub version: Option<&'a str>,
    /// Prefers the newest release that meets it over `version`. Daemons of an older duplex core ignore it.
    pub requirement: Option<&'a str>,
    /// Stops running tasks instead of refusing the update.
    pub force: bool,
}

#[derive(Debug, Clone)]
pub struct UpdateReport {
    pub previous_version: String,
    pub result: UpdateResult,
}

impl DaemonUpdate<'_> {
    pub async fn run(&self, access: &DaemonAccess) -> Result<UpdateReport, ConnectFailure> {
        let refuse = |obstacle| {
            ConnectFailure::UpdateRefusal(UpdateRefusal {
                port: access.port,
                obstacle,
            })
        };

        match DaemonHostClient::connect(access).await {
            Ok(host) => {
                let result = host
                    .update(self.version, self.requirement, self.force)
                    .await
                    .map_err(|failure| {
                        refuse(match failure {
                            RequestFailure::Refusal(failure) => UpdateObstacle::Refusal(failure),
                            RequestFailure::Connection => UpdateObstacle::Closure,
                        })
                    })?;

                Ok(UpdateReport {
                    previous_version: host.description().version.clone(),
                    result,
                })
            }
            Err(ConnectFailure::Incompatible(incompatibility))
                if incompatibility.is_daemon_older() =>
            {
                let Some(toolchain) = DaemonToolchain::find(access) else {
                    return Err(ConnectFailure::Incompatible(incompatibility));
                };

                self.run_toolchain(access, toolchain).await.map_err(refuse)
            }
            Err(failure) => Err(failure),
        }
    }

    async fn run_toolchain(
        &self,
        access: &DaemonAccess,
        toolchain: DaemonToolchain,
    ) -> Result<UpdateReport, UpdateObstacle> {
        toolchain
            .update(access, self.version, self.force)
            .await
            .map_err(UpdateObstacle::Toolchain)?;

        let replacement = DaemonToolchain::find(access).ok_or(UpdateObstacle::Closure)?;

        Ok(UpdateReport {
            previous_version: toolchain.version,
            result: UpdateResult {
                is_replacement: replacement.pid != toolchain.pid,
                version: replacement.version,
                pid: replacement.pid,
            },
        })
    }
}
