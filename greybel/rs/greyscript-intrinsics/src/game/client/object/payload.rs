use super::Kind;
use crate::protocol::ObjectId;
use crate::runtime::Handle;

#[derive(Debug, Clone)]
pub(crate) struct Access {
    pub object: Handle,
    pub computer: Option<Handle>,
    pub ftp: bool,
}

impl Access {
    #[must_use]
    pub(crate) fn new(object: Handle) -> Self {
        Self {
            object,
            computer: None,
            ftp: false,
        }
    }

    #[must_use]
    pub(crate) fn into_host_computer(self) -> Self {
        Self {
            object: self.computer.unwrap_or(self.object),
            computer: None,
            ftp: self.ftp,
        }
    }

    pub(crate) fn reference(&self) -> ObjectId {
        self.object.reference()
    }

    pub(in crate::game) fn kind(&self, plain_kind: Kind, ftp_kind: Kind) -> Kind {
        if self.ftp { ftp_kind } else { plain_kind }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ComputerAddress {
    pub public_ip: String,
    pub lan_ip: String,
}

#[derive(Debug, Clone)]
pub(crate) struct FileObject {
    pub object: Handle,
    pub ftp: bool,
}

impl FileObject {
    pub(crate) fn reference(&self) -> ObjectId {
        self.object.reference()
    }

    pub(crate) fn with_object(&self, object: Handle) -> Self {
        Self {
            object,
            ftp: self.ftp,
        }
    }
}

impl Handle {
    #[must_use]
    pub(crate) fn reference(&self) -> ObjectId {
        self.id()
    }
}
