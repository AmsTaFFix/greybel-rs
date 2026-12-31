use greyhack_world::World;

pub async fn is_rebooting(world: &World) -> bool {
    world
        .modules
        .core
        .networks
        .topology
        .find_computer(world.handle.player())
        .await
        .unwrap()
        .unwrap()
        .is_rebooting(world.handle.time_seconds())
}
