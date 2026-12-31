use greyhack_world::World;
use greyhack_world_core::Router;

use super::{create_world_options, read_routers};

pub async fn generate_world() -> (World, Vec<Router>) {
    let world = World::generate(&create_world_options(5, 12)).await.unwrap();
    let main_routers = read_routers(&world).await;

    (world, main_routers)
}
