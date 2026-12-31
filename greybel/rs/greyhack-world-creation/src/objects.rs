use greyhack_world_core::{Access, AccessHandle, AccessKind, ComputerId, RouterHandle, RouterId};
use greyhack_world_programs::ObjectTableHandle;
use greyhack_world_programs::protocol::ObjectId;

pub trait ObjectTableExt {
    fn add_router(&mut self, router: RouterId) -> ObjectId;
    fn add_computer(&mut self, access: Access) -> ObjectId;
}

impl ObjectTableExt for ObjectTableHandle<ComputerId> {
    fn add_router(&mut self, router: RouterId) -> ObjectId {
        self.insert(RouterHandle(router))
    }

    fn add_computer(&mut self, access: Access) -> ObjectId {
        self.insert(AccessHandle {
            access,
            kind: AccessKind::Computer,
        })
    }
}
