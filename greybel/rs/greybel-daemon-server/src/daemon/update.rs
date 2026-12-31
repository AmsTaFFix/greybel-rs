use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use duplex_core::Protocol;
use duplex_scheduler::Clock as _;
use futures_util::future::select;

use super::{Daemon, Platform};
use crate::protocol::host::{DaemonDescription, UpdateFailure, UpdateResult};
use crate::protocol::server::Daemon as DaemonProtocol;

pub(super) struct UpdateService<'a, P: Platform> {
    daemon: &'a Rc<Daemon<P>>,
}

impl<'a, P: Platform> UpdateService<'a, P> {
    const CLIENT_CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

    pub(super) const fn new(daemon: &'a Rc<Daemon<P>>) -> Self {
        Self { daemon }
    }

    pub(super) fn describe(&self) -> DaemonDescription {
        let info = self.daemon.platform.connection_policy().info();

        DaemonDescription {
            version: info.version,
            pid: info.pid,
            daemon_majors: vec![<DaemonProtocol as Protocol>::VERSION.major],
            tasks: self.daemon.tasks.active_programs(),
            toolchain_folder: info.toolchain_folder,
        }
    }

    pub(super) async fn update(
        &self,
        version: Option<&str>,
        requirement: Option<&str>,
        force: bool,
    ) -> Result<UpdateResult, UpdateFailure> {
        let replacement =
            self.daemon
                .platform
                .replacement()
                .map_err(|error| UpdateFailure::Unavailable {
                    message: error.message,
                })?;

        self.check_idle(force)?;

        let target = replacement.resolve(version, requirement).await?;
        let info = self.daemon.platform.connection_policy().info();

        if target.version == info.version {
            return Ok(UpdateResult {
                version: info.version,
                pid: info.pid,
                is_replacement: false,
            });
        }

        self.check_idle(force)?;

        for id in self.daemon.tasks.active_ids() {
            let _ = self
                .daemon
                .tasks
                .stop(self.daemon, id, "the daemon was updated");
        }

        let _ = self.daemon.tasks.create_idle_event().await;
        let pid = replacement.replace(&target).await?;

        Ok(UpdateResult {
            version: target.version,
            pid,
            is_replacement: true,
        })
    }

    pub(super) async fn stop_after_response(&self, connection: u64) {
        let close_event = self.daemon.connections.find_host_close_event(connection);
        let sleep = self
            .daemon
            .platform
            .scheduler()
            .sleep(Self::CLIENT_CLOSE_TIMEOUT);

        if let Some(close_event) = close_event {
            let _ = select(pin!(close_event), pin!(sleep)).await;
        }

        self.daemon.request_shutdown();
    }

    fn check_idle(&self, force: bool) -> Result<(), UpdateFailure> {
        let tasks = self.daemon.tasks.active_programs();

        if tasks.is_empty() || force {
            Ok(())
        } else {
            Err(UpdateFailure::Busy { tasks })
        }
    }
}
