use greyhack_world_effects::BoxFuture;

use crate::{Result, WorldRef};

pub trait PlayerTraceService {
    fn read_player_token_trace<'a>(&'a self, world: &'a WorldRef) -> BoxFuture<'a, Result<String>>;
}
