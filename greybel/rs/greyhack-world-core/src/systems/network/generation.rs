use greyhack_world_effects::BoxFuture;

use crate::{Result, RouterId, WorldRef};

pub trait NetworkGeneration {
    /// Generates unmade networks; implemented by the creation domain.
    fn find_or_generate_router<'a>(
        &'a self,
        world: &'a WorldRef,
        public_ip: &'a str,
    ) -> BoxFuture<'a, Result<Option<RouterId>>>;
}
