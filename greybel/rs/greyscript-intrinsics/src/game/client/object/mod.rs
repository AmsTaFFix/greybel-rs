mod create;
mod kind;
mod library;
mod payload;
mod prototype;

pub(crate) use create::{
    create, create_computer, create_file, create_from_id, create_partial, create_shell, handle,
};
use greybel_interpreter::{Value, Vm};
use greybel_symbols::names::ISA;
pub(crate) use kind::Kind;
pub(in crate::game) use library::from_include;
pub(crate) use payload::{Access, ComputerAddress, FileObject};

use crate::protocol::{ObjectId, Port};
use crate::runtime::Handle;

#[derive(Debug)]
pub(crate) enum GameObject {
    Shell(Access),
    Computer(Access),
    File(FileObject),
    Port(Port),
    Router(Handle),
    Metaxploit(Handle),
    Crypto(Handle),
    AptClient(Handle),
    Blockchain(Handle),
    Wallet(Handle),
    Coin(Handle),
    SubWallet(Handle),
    MetaMail(Handle),
    Service(Handle),
    MetaLib(Handle),
    NetSession(Handle),
    Ctf(Handle),
    SmartAppliance(Handle),
    TrafficNet(Handle),
    DebugLibrary(Handle),
    Admin,
    AdminNetwork(String),
    AdminComputer(ComputerAddress),
    /// Script object serial used by `GuiState`.
    Gui(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ObjectKey {
    Server(u32),
    Port {
        number: u16,
        internal_port: u16,
        service: String,
        lan_ip: String,
        close_status: bool,
        visible: bool,
    },
    Admin,
    AdminNetwork(String),
    AdminComputer {
        public_ip: String,
        lan_ip: String,
    },
    Gui(u64),
}

impl GameObject {
    pub(crate) fn key(&self) -> ObjectKey {
        match (self.reference(), self) {
            (Some(id), _) => ObjectKey::Server(id.id),
            (None, Self::Port(port)) => ObjectKey::Port {
                number: port.number,
                internal_port: port.internal_port,
                service: port.service.clone(),
                lan_ip: port.lan_ip.clone(),
                close_status: port.closed,
                visible: port.visible,
            },
            (None, Self::AdminNetwork(public_ip)) => ObjectKey::AdminNetwork(public_ip.clone()),
            (None, Self::Gui(serial)) => ObjectKey::Gui(*serial),
            (None, Self::AdminComputer(address)) => ObjectKey::AdminComputer {
                public_ip: address.public_ip.clone(),
                lan_ip: address.lan_ip.clone(),
            },
            (None, _) => ObjectKey::Admin,
        }
    }

    pub(crate) fn reference(&self) -> Option<ObjectId> {
        match self {
            Self::Shell(access) | Self::Computer(access) => Some(access.reference()),
            Self::File(file) => Some(file.reference()),
            Self::Router(handle)
            | Self::Metaxploit(handle)
            | Self::Crypto(handle)
            | Self::AptClient(handle)
            | Self::Blockchain(handle)
            | Self::Wallet(handle)
            | Self::Coin(handle)
            | Self::SubWallet(handle)
            | Self::MetaMail(handle)
            | Self::Service(handle)
            | Self::MetaLib(handle)
            | Self::NetSession(handle)
            | Self::Ctf(handle)
            | Self::SmartAppliance(handle)
            | Self::TrafficNet(handle)
            | Self::DebugLibrary(handle) => Some(handle.reference()),
            Self::Port(_)
            | Self::Admin
            | Self::AdminNetwork(_)
            | Self::AdminComputer(_)
            | Self::Gui(_) => None,
        }
    }
}

#[must_use]
pub(crate) fn is_game_map(vm: &Vm, this: &Value) -> bool {
    let Value::Map(id) = this else {
        return false;
    };

    id.handle::<GameObject>(vm.heap()).is_some() || prototype::is_type_map(vm, *id)
}

#[must_use]
pub(crate) fn find_object<'v>(vm: &'v Vm, this: &Value) -> Option<&'v GameObject> {
    let Value::Map(id) = this else {
        return None;
    };

    id.handle::<GameObject>(vm.heap())
}

#[must_use]
pub(crate) fn find_method_object<'v>(
    vm: &'v Vm,
    this: &Value,
    method: &str,
) -> Option<&'v GameObject> {
    let Value::Map(id) = this else {
        return None;
    };
    let heap = vm.heap();
    let object = id.handle::<GameObject>(heap)?;
    let Some(Value::Map(isa)) = id.get_str(heap, ISA) else {
        return None;
    };

    isa.get_str(heap, method)?;

    Some(object)
}
