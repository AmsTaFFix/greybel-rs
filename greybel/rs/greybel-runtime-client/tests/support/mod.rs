use std::path::PathBuf;
use std::time::Duration;

use greybel_daemon_client::DaemonCommand;
use greybel_daemon_server::DaemonAccess;
use greybel_runtime_client::{WorldServerCommand, WorldService};

pub fn create_world_service(worlds: Option<&str>) -> WorldService {
    WorldService::new(
        DaemonAccess {
            port: 1,
            token_file: PathBuf::from("token"),
        },
        DaemonCommand::new("greybel-daemon", Vec::<String>::new(), Duration::ZERO),
        WorldServerCommand::new(Vec::<String>::new()).with_worlds(worlds.map(PathBuf::from)),
        Duration::ZERO,
    )
}
