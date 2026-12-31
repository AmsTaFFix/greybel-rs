use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greyhack_behaviour::{LibraryKind, ServiceId};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_libraries::Library;
use greyhack_world_operations::WorldServer;

pub async fn create_player_server() -> (WorldServer, String, String, String) {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let file = world
        .modules
        .core
        .files
        .lookup
        .find_file(player, "/lib/libssh.so", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .set_full_library_of(
            &file,
            Some(&Library {
                kind: LibraryKind::Ssh,
                version: "1.0.0".to_owned(),
                zones: Vec::new(),
            }),
        )
        .await
        .unwrap();
    world
        .modules
        .services
        .installer
        .install_service(player, ServiceId::Ssh, "1.0.0")
        .await
        .unwrap();

    let public_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(player)
        .await
        .unwrap();
    let lan_ip = world
        .modules
        .core
        .networks
        .topology
        .find_computer(player)
        .await
        .unwrap()
        .unwrap()
        .local_ip;
    let password = world
        .modules
        .core
        .computers
        .users
        .list_users(player)
        .await
        .unwrap()[0]
        .password
        .clone();

    (
        WorldServer::new(world, Rc::new(ManualClock::new_constant()))
            .await
            .unwrap(),
        public_ip,
        lan_ip,
        password,
    )
}
