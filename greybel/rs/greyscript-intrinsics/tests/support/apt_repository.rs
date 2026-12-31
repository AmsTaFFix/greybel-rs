use greybel_test_support::future::block_on;
use greyhack_behaviour::{NetworkKind, derive_kind_for_ip};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_creation::NetworkOptions;

pub fn create_hackshop_world() -> (World, String) {
    let world = block_on(World::new(&PlayerOptions::default())).unwrap();
    let address = (1..=u16::MAX)
        .map(|n| format!("8.8.{}.{}", n >> 8, n & 0xff))
        .find(|address| {
            derive_kind_for_ip(&world.handle.world_seed(), address) == NetworkKind::HackShop
        })
        .expect("an address of a HackShop");

    block_on(
        world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                public_ip: Some(address.clone()),
                domain: Some("shop.test".to_owned()),
                computers: Some(1),
                ..NetworkOptions::default()
            }),
    )
    .unwrap();

    (world, address)
}
