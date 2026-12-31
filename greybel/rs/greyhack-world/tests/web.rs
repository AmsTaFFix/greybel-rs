#![cfg(all(target_arch = "wasm32", target_os = "unknown"))]

use greyhack_world::{PlayerOptions, World, WorldDatabase, WorldOptions};
use greyhack_world_core::Database;
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
async fn should_open_the_world_it_saved_on_the_web() {
    let world = World::generate(&WorldOptions {
        seed: 7,
        networks: 2,
        player: PlayerOptions::default(),
    })
    .await
    .expect("a generated world");
    let database = Database::open_in_memory()
        .await
        .expect("an in-memory database");

    world.save_into(&database).await.expect("the world saves");

    let loaded_world = World::load(&database).await.expect("the world loads");

    assert_eq!(
        (
            loaded_world.seed(),
            loaded_world.player(),
            loaded_world.date()
        ),
        (
            world.handle.world().seed,
            world.handle.player(),
            world.date()
        )
    );
    assert_eq!(
        loaded_world
            .modules
            .core
            .networks
            .routers
            .list_public_addresses()
            .await
            .unwrap(),
        world
            .modules
            .core
            .networks
            .routers
            .list_public_addresses()
            .await
            .unwrap()
    );
}
