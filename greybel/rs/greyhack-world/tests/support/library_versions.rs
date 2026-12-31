use greyhack_behaviour::{LibraryKind, MAX_WEAKNESS_USES, Reward};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_libraries::Library;

use super::exploit_shop::{VERSION, create_named_weakness, create_zone, install_library};

pub const SSH: LibraryKind = LibraryKind::Ssh;

pub async fn newest_library(world: &World, kind: LibraryKind) -> Library {
    world
        .modules
        .libraries
        .generator
        .latest_full_library(kind)
        .await
        .unwrap()
        .expect("the world has the library")
}

pub async fn exhaust_weakness_uses(world: &mut World, unsec_value: &str) {
    for _ in 0..MAX_WEAKNESS_USES {
        world
            .modules
            .libraries
            .versions
            .count_weakness_use(SSH, "0x10", unsec_value)
            .await
            .unwrap();
    }
}

pub async fn create_hidden_world() -> World {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    install_library(
        &world,
        world.handle.player(),
        SSH,
        VERSION,
        vec![
            create_zone(
                "0x10",
                false,
                vec![
                    create_named_weakness("buffer", Reward::Shell, "guest", true),
                    create_named_weakness("loop", Reward::Computer, "root", true),
                ],
            ),
            create_zone(
                "0x20",
                true,
                vec![create_named_weakness("deep", Reward::Shell, "root", true)],
            ),
        ],
    )
    .await;

    world
}
