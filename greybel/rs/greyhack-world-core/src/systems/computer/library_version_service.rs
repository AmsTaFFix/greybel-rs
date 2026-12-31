use greyhack_behaviour::LibraryKind;
use greyhack_world_effects::BoxFuture;

use crate::{ComputerId, LibraryId, NetworkId, Result, WorldRef};

pub trait LibraryVersionService {
    /// Preserves zones and weaknesses (`RedGlobal.ShouldRestore`).
    fn set_library_version<'a>(
        &'a self,
        world: &'a WorldRef,
        computer: ComputerId,
        path: &'a str,
        version: &'a str,
    ) -> BoxFuture<'a, Result<bool>> {
        let _ = (world, computer, path, version);

        Box::pin(async { Ok(false) })
    }

    /// Grey Hack `VersionsControl.GetRandomLibContent(routerNode, libName)`.
    fn find_network_library(
        &self,
        network: NetworkId,
        kind: LibraryKind,
    ) -> BoxFuture<'_, Result<Option<LibraryId>>> {
        let _ = (network, kind);

        Box::pin(async { Ok(None) })
    }
}
