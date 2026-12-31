use greyhack_behaviour::WorldSeed;

pub fn create_world_seed(byte: u8) -> WorldSeed {
    WorldSeed::new(vec![byte; 32])
}
