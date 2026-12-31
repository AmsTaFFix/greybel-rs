macro_rules! id_numbers {
    ($($id:ident),*) => {$(
        impl $id {
            #[must_use]
            pub const fn new(number: u32) -> Self {
                Self(number)
            }

            #[must_use]
            pub const fn number(self) -> u32 {
                self.0
            }
        }
    )*};
}

pub mod computer;
mod library;
pub mod network;
mod person;
mod trace_kind;

pub use computer::failure::{FileFailure, NetCardFailure, ProcessFailure, UserFailure};
pub use computer::filesystem::{
    CopyReport, DraftKind, FileSystemDraft, Node, NodeDraft, NodeId, NodeKind,
};
pub use computer::startup::StartupFailure;
pub use computer::user::User;
pub use computer::{
    Computer, ComputerDraft, ComputerId, Cpu, Gpu, HardDisk, Hardware, LanPlace, MinerHardware,
    Motherboard, NetCard, Part, Port, PortForward, PowerSupply, Process, Ram, STANDARD_DISK_MB,
    STANDARD_RAM_MB, SavedNetwork, SavedWifiFailure,
};
pub use library::{Library, LibraryId};
pub use network::failure::{ConnectionFailure, LoginFailure, ServiceFailure};
pub use network::router::{Contact, NetworkDraft, Router, RouterDraft, RouterId};
pub use network::{Network, NetworkId};
pub use person::{Person, PersonId};
pub use trace_kind::TraceKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoinId(pub u32);

id_numbers!(
    ComputerId, RouterId, NodeId, CoinId, PersonId, NetworkId, LibraryId
);
