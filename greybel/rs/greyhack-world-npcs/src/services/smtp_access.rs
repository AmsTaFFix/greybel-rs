use greyhack_world_core::{Access, ComputerId, WorldError};
use greyhack_world_programs::protocol::ObjectId;
use greyhack_world_programs::{ObjectTableHandle, RouteResult};

pub trait SmtpAccess {
    fn access(
        &self,
        objects: &ObjectTableHandle<ComputerId>,
        object: ObjectId,
    ) -> RouteResult<Access, WorldError>;
}
