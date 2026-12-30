use greybel_test_support::future::block_on;
use greyhack_behaviour::ServiceId;
use greyhack_world::World;
use greyhack_world_core::{ComputerId, LoginFailure, RouterId};

use super::read_routers;

pub const SERVICE_SEED: u64 = 9;

pub fn format_literal(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

pub struct ServiceTarget {
    pub router: RouterId,
    pub computer: ComputerId,
    pub address: String,
    pub port: u16,
    pub service: String,
    pub user: String,
    pub password: String,
}

pub fn find_first_remote_service(world: &World) -> ServiceTarget {
    list_remote_services(world)
        .into_iter()
        .next()
        .expect("an SSH or FTP service")
}

/// The SSH and FTP services outside the player's network.
pub fn list_remote_services(world: &World) -> Vec<ServiceTarget> {
    let player = world.handle.player();
    let mut services = Vec::new();

    for router in read_routers(world) {
        let devices = block_on(world.modules.core.networks.topology.list_devices(router.id))
            .expect("the world reads");

        if devices.contains(&player) {
            continue;
        }

        for forward in block_on(
            world
                .modules
                .core
                .networks
                .router_config
                .list_port_forwards(router.id),
        )
        .expect("the world reads")
        {
            if !matches!(forward.port.service, ServiceId::Ssh | ServiceId::Ftp) {
                continue;
            }

            let user = block_on(
                world
                    .modules
                    .core
                    .computers
                    .users
                    .list_users(forward.computer),
            )
            .expect("the world reads")[0]
                .clone();

            services.push(ServiceTarget {
                router: router.id,
                computer: forward.computer,
                address: router.public_ip.clone(),
                port: forward.number,
                service: forward.port.service.name().to_owned(),
                user: user.name,
                password: user.password,
            });
        }
    }

    services
}

pub fn create_rebooted_service() -> (World, ServiceTarget) {
    let world = block_on(World::generate(&crate::support::create_world_options(
        SERVICE_SEED,
        1,
    )))
    .expect("a generated world");
    let target = find_first_remote_service(&world);

    block_on(
        world
            .modules
            .core
            .computers
            .processes
            .reboot(target.computer, false),
    )
    .unwrap();

    (world, target)
}

pub fn connect_to(world: &mut World, target: &ServiceTarget) -> Result<ComputerId, LoginFailure> {
    let player = world.handle.player();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
}
