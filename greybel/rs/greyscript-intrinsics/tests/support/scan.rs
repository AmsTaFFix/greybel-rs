use greybel_test_support::future::block_on;
use greyhack_behaviour::{LibraryKind, ServiceId};
use greyhack_world::World;
use greyhack_world_core::ComputerId;
use greyhack_world_libraries::Library;

use super::network::format_literal;
use super::{create_world_options, read_library, read_routers, set_library};

pub struct Target {
    pub address: String,
    pub computer: ComputerId,
}

pub fn find_ssh_target(world: &World) -> Target {
    read_routers(world)
        .into_iter()
        .skip(1)
        .find_map(|router| {
            block_on(world.modules.core.networks.topology.list_devices(router.id))
                .expect("the world reads")
                .into_iter()
                .find_map(|id| {
                    block_on(world.modules.core.computers.processes.list_ports(id))
                        .expect("the world reads")
                        .iter()
                        .any(|port| port.service == ServiceId::Ssh)
                        .then(|| Target {
                            address: router.public_ip.clone(),
                            computer: id,
                        })
                })
        })
        .expect("a remote SSH target")
}

pub fn create_scan_world(
    metaxploit_version: &str,
    library_version: &str,
) -> (World, Target, String) {
    let world = block_on(World::generate(&create_world_options(7, 3))).expect("a generated world");
    let target = find_ssh_target(&world);
    let player = world.handle.player();

    set_library(
        &world,
        player,
        "/lib/metaxploit.so",
        &Library {
            kind: LibraryKind::Metaxploit,
            version: metaxploit_version.to_owned(),
            zones: Vec::new(),
        },
    );

    let source = read_library(&world, target.computer, "/lib/libssh.so");

    set_library(
        &world,
        player,
        "/lib/libssh.so",
        &Library {
            kind: LibraryKind::Ssh,
            version: library_version.to_owned(),
            zones: source.zones,
        },
    );

    let installed_library = read_library(&world, player, "/lib/libssh.so");
    let address = installed_library
        .zones
        .iter()
        .find(|zone| !zone.hide)
        .unwrap()
        .address
        .clone();

    let code = format!(
        "meta = include_lib(\"/lib/metaxploit.so\")\nlib = meta.load(\"/lib/libssh.so\")\nprint meta.scan(lib).len\nprint meta.scan_address(lib, {})",
        format_literal(&address)
    );

    (world, target, code)
}
