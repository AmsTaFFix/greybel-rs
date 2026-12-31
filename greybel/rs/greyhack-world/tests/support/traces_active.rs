use greyhack_behaviour::{NetworkKind, Rng, SECONDS_PER_DAY, derive_kind_for_ip};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{ComputerId, NetworkId};
use greyhack_world_creation::NetworkOptions;

pub(crate) const DAY: u64 = SECONDS_PER_DAY;
pub(crate) const LEVEL_FIVE: u32 = 275 * 25;

pub async fn create_world_with_network(kind: NetworkKind) -> (World, NetworkId) {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let mut rng = Rng::new(7);
    let address = loop {
        let address = rng.draw_public_ip();

        if derive_kind_for_ip(&world.handle.world().world_seed, &address) == kind
            && world
                .modules
                .core
                .networks
                .routers
                .find_router_at(&address)
                .await
                .unwrap()
                .is_none()
        {
            break address;
        }
    };
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            public_ip: Some(address),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let network = world
        .modules
        .core
        .networks
        .find_router(router)
        .await
        .unwrap()
        .unwrap()
        .network;

    (world, network)
}

pub async fn public_ip(world: &World, network: NetworkId) -> String {
    world
        .modules
        .core
        .networks
        .topology
        .find_main_router(network)
        .await
        .unwrap()
        .unwrap()
        .public_ip
}

pub(crate) const BANK_SHARES: u32 = 1_000_000;

pub async fn create_bank_world() -> (World, NetworkId, String, u32, ComputerId) {
    let (world, network) = create_world_with_network(NetworkKind::Bank).await;
    let address = public_ip(&world, network).await;
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap()
        .unwrap();
    let exp = u32::from(
        world
            .modules
            .npcs
            .npcs
            .network_admin(network)
            .await
            .unwrap()
            .unwrap()
            .pc_experience,
    );
    let router = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&address)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .npcs
        .schedules
        .set_npc_login(admin, true)
        .await
        .unwrap();
    world
        .modules
        .npcs
        .schedules
        .set_npc_forced_login(admin, Some(world.handle.time_seconds() + 30 * DAY))
        .await
        .unwrap();

    (world, network, address, exp, router.id.computer())
}
