use std::future::Future;
use std::pin::Pin;

use greyhack_world_core::{Access, ComputerId, WorldError};
use greyhack_world_programs::protocol::ObjectId;
use greyhack_world_programs::{ObjectTableHandle, RouteResult};

pub type ObjectAccessFuture<'a, T> = Pin<Box<dyn Future<Output = RouteResult<T, WorldError>> + 'a>>;

pub trait LibraryObjectAccess {
    fn metaxploit_access(
        &self,
        objects: &ObjectTableHandle<ComputerId>,
        object: ObjectId,
    ) -> RouteResult<Access, WorldError>;

    fn flood_session<'a>(
        &'a self,
        objects: &'a ObjectTableHandle<ComputerId>,
        object: ObjectId,
    ) -> ObjectAccessFuture<'a, Option<(ComputerId, ComputerId)>>;
}
