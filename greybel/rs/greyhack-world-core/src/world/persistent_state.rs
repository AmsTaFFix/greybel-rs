use greyhack_world_effects::BoxFuture;

use crate::{Result, WorldRef};

pub trait PersistentState {
    /// Runs after core loads `world_meta`.
    fn load_state<'a>(&'a self, world: &'a WorldRef) -> BoxFuture<'a, Result<()>> {
        let _ = world;

        Box::pin(async { Ok(()) })
    }

    /// Runs when core commits `world_meta`.
    fn save_state<'a>(&'a self, world: &'a WorldRef) -> BoxFuture<'a, Result<()>> {
        let _ = world;

        Box::pin(async { Ok(()) })
    }
}
