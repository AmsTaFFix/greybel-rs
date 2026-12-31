use greyhack_behaviour::{NetworkKind, Rng, derive_kind_for_ip};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{ComputerId, NetworkId};
use greyhack_world_creation::NetworkOptions;
use greyhack_world_npcs::Npc;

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

pub async fn find_admin(world: &World, network: NetworkId) -> Npc {
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap()
        .unwrap();

    world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap()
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

pub async fn list_accounts(world: &World, computer: ComputerId) -> Vec<(String, String)> {
    world
        .modules
        .core
        .computers
        .list_users(computer)
        .await
        .unwrap()
        .into_iter()
        .map(|user| (user.name, user.password))
        .collect()
}

pub async fn list_homes(world: &World, computer: ComputerId) -> Vec<String> {
    let home = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .lookup
        .list_folders(&home)
        .await
        .unwrap()
        .into_iter()
        .map(|folder| folder.name().to_owned())
        .collect()
}
