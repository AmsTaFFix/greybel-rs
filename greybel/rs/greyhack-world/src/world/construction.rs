use greyhack_behaviour::hash_fnv1a_64;
use greyhack_world_core::{CoreModule, Database, Result};
use greyhack_world_creation::NetworkOptions;

use crate::World;
use crate::generation::{PlayerOptions, WorldOptions, generate_player_world};
use crate::storage::WorldDatabase;

impl World {
    pub async fn new(player: &PlayerOptions) -> Result<Self> {
        Self::generate(&WorldOptions {
            seed: 0,
            networks: 0,
            player: player.clone(),
        })
        .await
    }

    pub async fn from_seed(seed: &str, player: &PlayerOptions) -> Result<Self> {
        Self::generate(&WorldOptions {
            seed: hash_fnv1a_64(seed),
            networks: 0,
            player: player.clone(),
        })
        .await
    }

    pub async fn generate(options: &WorldOptions) -> Result<Self> {
        Self::generate_in(options, Database::open_in_memory().await?).await
    }

    pub async fn generate_in(options: &WorldOptions, db: Database) -> Result<Self> {
        let world = generate_player_world(options, db).await?;

        for _ in 0..options.networks {
            world.begin().await?;
            world
                .modules
                .creation
                .network_generation
                .add_network(&NetworkOptions::default())
                .await?;
            world.commit().await?;
        }

        Ok(world)
    }

    pub async fn load(db: &Database) -> Result<Self> {
        let (handle, core, _) = CoreModule::load(db).await?;
        let world = Self::from_core(handle, core);

        world.modules.core.load_state().await?;
        world.modules.libraries.check.ensure().await?;
        world.modules.economy.daily_upkeep.ensure_schedule().await?;

        Ok(world)
    }
}
