use std::path::Path;

use greybel_daemon_server::{
    DaemonAccess, DaemonControl, DaemonProcess, DaemonRun, DaemonShutdown,
};
use tokio::task::LocalSet;

use crate::{DaemonCommand, DaemonHostClient, DaemonStart};

pub struct HostControl;

impl HostControl {
    fn block_on<F: Future>(future: F) -> F::Output {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        LocalSet::new().block_on(&runtime, future)
    }

    fn list_access(folder: &Path) -> Vec<DaemonAccess> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| DaemonAccess::from_token_file(entry.path()))
            .collect()
    }

    /// Windows compares paths without case.
    fn is_same_folder(left: &Path, right: &Path) -> bool {
        let canonicalize = |path: &Path| {
            let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());

            if cfg!(windows) {
                path.to_string_lossy().to_lowercase().into()
            } else {
                path
            }
        };

        canonicalize(left) == canonicalize(right)
    }
}

impl DaemonControl for HostControl {
    fn start(&self, access: &DaemonAccess, process: DaemonProcess) -> Result<(u32, bool), String> {
        let command = DaemonCommand::from_process(process);

        Self::block_on(DaemonStart::new(access, &command).run())
            .map_err(|failure| failure.to_string())
    }

    fn stop(&self, access: &DaemonAccess) -> Result<bool, String> {
        Self::block_on(DaemonHostClient::stop(access)).map_err(|failure| failure.to_string())
    }

    /// A token file can remain after its daemon is killed, and another program can reuse its port, so the run lock
    /// identifies the daemon.
    fn stop_version(
        &self,
        folder: &Path,
        version: &str,
        toolchain_folder: &Path,
    ) -> Vec<DaemonShutdown> {
        Self::block_on(async {
            let mut shutdowns = Vec::new();

            for access in Self::list_access(folder) {
                let Ok(Some(run)) = DaemonRun::find(&access.run_lock()) else {
                    continue;
                };
                let is_target = run.toolchain == version
                    && run
                        .toolchain_folder
                        .is_some_and(|folder| Self::is_same_folder(&folder, toolchain_folder));

                if !is_target {
                    continue;
                }

                let start_lock = access
                    .start_lock()
                    .acquire(DaemonStart::LOCK_TIMEOUT)
                    .await
                    .ok()
                    .flatten();

                match DaemonHostClient::stop(&access).await {
                    Ok(true) => shutdowns.push(DaemonShutdown {
                        port: access.port,
                        start_lock,
                    }),
                    _ => {
                        if let Some(start_lock) = start_lock {
                            let _ = start_lock.remove();
                        }
                    }
                }
            }

            shutdowns
        })
    }
}
