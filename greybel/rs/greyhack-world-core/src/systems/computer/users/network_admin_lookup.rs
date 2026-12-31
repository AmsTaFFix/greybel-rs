use greyhack_world_effects::BoxFuture;

use crate::{NetworkId, PersonId, Result, WorldRef};

pub trait NetworkAdminLookup {
    /// Implemented by the npcs domain.
    fn find_network_admin_person<'a>(
        &'a self,
        world: &'a WorldRef,
        network: NetworkId,
    ) -> BoxFuture<'a, Result<Option<PersonId>>> {
        let _ = (world, network);

        Box::pin(async { Ok(None) })
    }
}
