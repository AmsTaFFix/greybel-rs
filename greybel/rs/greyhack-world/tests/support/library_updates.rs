use greyhack_behaviour::LibraryKind;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::ComputerId;
use greyhack_world_creation::{ComputerOptions, NetworkOptions};
use greyhack_world_libraries::Library;

use super::read_router;

pub const SSH: &str = "libssh.so";
pub const SSH_PATH: &str = "/lib/libssh.so";
pub const FTP_PATH: &str = "/lib/libftp.so";

pub async fn create_world() -> World {
    World::new(&PlayerOptions::default()).await.unwrap()
}

pub async fn create_network_with_versions(
    world: &mut World,
    versions: &[&str],
) -> (String, Vec<ComputerId>) {
    let router_id = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            computers: Some(0),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let public_ip = read_router(world, router_id).await.public_ip;
    let mut computers = Vec::new();

    for version in versions {
        let computer = world
            .modules
            .creation
            .network_generation
            .add_computer_to(
                router_id,
                &ComputerOptions {
                    services: Some(vec!["ssh".to_owned(), "ftp".to_owned()]),
                    ..ComputerOptions::default()
                },
            )
            .await
            .unwrap()
            .expect("a computer");

        assert!(
            world
                .modules
                .core
                .computers
                .hardware
                .set_library_version(computer, "/lib/libssh.so", version)
                .await
                .unwrap()
        );
        computers.push(computer);
    }

    (public_ip, computers)
}

pub async fn version_of(world: &World, computer: ComputerId, path: &str) -> String {
    world
        .modules
        .libraries
        .generator
        .full_file_library(computer, path, false)
        .await
        .unwrap()
        .expect("a library file")
        .version
}

pub async fn ssh_port_version(world: &World, computer: ComputerId) -> String {
    world
        .modules
        .core
        .computers
        .processes
        .list_ports(computer)
        .await
        .unwrap()
        .into_iter()
        .find(|port| port.service == greyhack_behaviour::ServiceId::Ssh)
        .expect("an SSH port")
        .version
}

pub fn create_library(kind: LibraryKind, version: &str) -> Library {
    Library {
        kind,
        version: version.to_owned(),
        zones: Vec::new(),
    }
}
