use std::any::Any;

use greyhack_world_core::{Access, ComputerId, WorldError};
use greyhack_world_programs::protocol::ObjectId;
use greyhack_world_programs::{
    Handle, ObjectClass, ObjectIdentity, ObjectReach, ObjectTable as TreeObjects, ObjectTableHandle,
};

use crate::routes::Result;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CryptoHandle(pub Access);

impl Handle<ComputerId> for CryptoHandle {
    const CLASS: ObjectClass = ObjectClass::Crypto;

    fn identity(&self) -> ObjectIdentity {
        ObjectIdentity::from_value(Self::CLASS, self)
    }

    fn has_same_identity(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<Self>() == Some(self)
    }

    fn reach(&self) -> Option<ObjectReach<ComputerId>> {
        Some(ObjectReach::Computer(self.0.computer))
    }
}

pub trait ObjectTableExt {
    fn crypto(&self, id: ObjectId) -> Result<Access>;
}

impl ObjectTableExt for TreeObjects<ComputerId> {
    fn crypto(&self, id: ObjectId) -> Result<Access> {
        Ok(self.get::<CryptoHandle, WorldError>(id)?.0.clone())
    }
}

impl ObjectTableExt for ObjectTableHandle<ComputerId> {
    fn crypto(&self, id: ObjectId) -> Result<Access> {
        self.read(|objects| ObjectTableExt::crypto(objects, id))
    }
}
