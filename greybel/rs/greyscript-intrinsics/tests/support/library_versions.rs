use greybel_test_support::future::block_on;
use greyhack_world::{PlayerOptions, World};

pub fn create_plain_world() -> World {
    block_on(World::new(&PlayerOptions::default())).unwrap()
}
