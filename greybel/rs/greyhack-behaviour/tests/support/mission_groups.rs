use greyhack_behaviour::WorldSeed;

pub fn create_world_seed() -> WorldSeed {
    WorldSeed::new((0..32).collect())
}
