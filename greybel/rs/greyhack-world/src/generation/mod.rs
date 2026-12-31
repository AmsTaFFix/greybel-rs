pub(crate) mod player_world;
pub(crate) mod preset;

pub(crate) use player_world::generate_player_world;
pub use preset::PlayerOptions;

#[derive(Debug, Clone)]
pub struct WorldOptions {
    pub seed: u64,
    pub networks: u32,
    pub player: PlayerOptions,
}

impl Default for WorldOptions {
    fn default() -> Self {
        Self {
            seed: 0,
            networks: 5,
            player: PlayerOptions::default(),
        }
    }
}
