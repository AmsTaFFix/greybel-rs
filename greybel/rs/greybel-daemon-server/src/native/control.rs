use std::path::Path;

use super::launch::DaemonProcess;
use super::lock::LockGuard;
use crate::DaemonAccess;

/// Clients wait for `start_lock` before they start a daemon on `port` again; absent when it can't be taken within
/// the start lock's timeout.
#[derive(Debug)]
pub struct DaemonShutdown {
    pub port: u16,
    pub start_lock: Option<LockGuard>,
}

/// Implemented by `greybel-daemon-client` through the daemon-host protocol; that crate depends on this one.
pub trait DaemonControl {
    fn start(&self, access: &DaemonAccess, process: DaemonProcess) -> Result<(u32, bool), String>;
    /// Waits for tasks to end before closing the connection.
    fn stop(&self, access: &DaemonAccess) -> Result<bool, String>;
    /// Only daemons using `toolchain_folder` are selected; each one's start lock is taken before it stops.
    fn stop_version(
        &self,
        folder: &Path,
        version: &str,
        toolchain_folder: &Path,
    ) -> Vec<DaemonShutdown>;
}
