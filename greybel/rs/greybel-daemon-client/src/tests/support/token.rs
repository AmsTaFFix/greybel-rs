use greybel_daemon_server::DaemonAccess;
use greybel_test_support::TempFolder;

use crate::ConnectFailure;

pub(super) const PORT: u16 = 41799;

pub(super) fn create_denial(access: &DaemonAccess) -> ConnectFailure {
    ConnectFailure::Denial {
        port: PORT,
        token_file: access.token_file.clone(),
    }
}

pub(super) async fn connect() -> Result<(), ConnectFailure> {
    Ok(())
}

pub(super) fn create_access_with_token(folder: &TempFolder) -> DaemonAccess {
    DaemonAccess {
        port: PORT,
        token_file: folder.path().join("daemon.token"),
    }
}
