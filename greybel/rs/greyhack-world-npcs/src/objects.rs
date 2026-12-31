use std::any::Any;

use greyhack_world_core::{Access, ComputerId, WorldError};
use greyhack_world_programs::protocol::ObjectId;
use greyhack_world_programs::{
    Handle, ObjectClass, ObjectIdentity, ObjectReach, ObjectTable as TreeObjects, ObjectTableHandle,
};

use crate::Email;
use crate::routes::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailRef {
    pub access: Access,
    pub address: String,
    /// Inbox snapshot from login; sending mail does not update it (`HelperMailUser.userMail`).
    pub emails: Vec<Email>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaMailHandle(pub MailRef);

impl Handle<ComputerId> for MetaMailHandle {
    const CLASS: ObjectClass = ObjectClass::MetaMail;

    fn identity(&self) -> ObjectIdentity {
        ObjectIdentity::from_value(Self::CLASS, &(&self.0.access, &self.0.address))
    }

    fn has_same_identity(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<Self>().is_some_and(|other| {
            self.0.access == other.0.access && self.0.address == other.0.address
        })
    }

    fn reach(&self) -> Option<ObjectReach<ComputerId>> {
        Some(ObjectReach::Computer(self.0.access.computer))
    }
}

pub trait ObjectTableExt {
    fn meta_mail(&self, id: ObjectId) -> Result<MailRef>;
    fn meta_mail_mut(&mut self, id: ObjectId) -> Result<MailRef>;
    fn set_meta_mail(&mut self, id: ObjectId, mail: MailRef) -> Result<()>;
}

impl ObjectTableExt for TreeObjects<ComputerId> {
    fn meta_mail(&self, id: ObjectId) -> Result<MailRef> {
        Ok(self.get::<MetaMailHandle, WorldError>(id)?.0.clone())
    }

    fn meta_mail_mut(&mut self, id: ObjectId) -> Result<MailRef> {
        Ok(self.get_mut::<MetaMailHandle, WorldError>(id)?.0.clone())
    }

    fn set_meta_mail(&mut self, id: ObjectId, mail: MailRef) -> Result<()> {
        self.get_mut::<MetaMailHandle, WorldError>(id)?.0 = mail;

        Ok(())
    }
}

impl ObjectTableExt for ObjectTableHandle<ComputerId> {
    fn meta_mail(&self, id: ObjectId) -> Result<MailRef> {
        self.read(|objects| ObjectTableExt::meta_mail(objects, id))
    }

    fn meta_mail_mut(&mut self, id: ObjectId) -> Result<MailRef> {
        self.write(|objects| ObjectTableExt::meta_mail_mut(objects, id))
    }

    fn set_meta_mail(&mut self, id: ObjectId, mail: MailRef) -> Result<()> {
        self.write(|objects| ObjectTableExt::set_meta_mail(objects, id, mail))
    }
}
