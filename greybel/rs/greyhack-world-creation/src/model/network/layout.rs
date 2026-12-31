use greyhack_behaviour::{LibraryKind, NetworkAdmin, NetworkKind};
use greyhack_world_core::{Contact, Port};
use greyhack_world_libraries::{ComputerDraft, RouterDraft};

#[derive(Debug, Clone)]
pub struct NetworkLayout {
    pub kind: NetworkKind,
    pub public_ip: String,
    pub position: [f32; 2],
    pub domain: String,
    pub contact: Option<Contact>,
    /// Main-router-first, parent-before-child order.
    pub nodes: Vec<LanNodeLayout>,
    pub admin: Option<NetworkAdmin>,
    pub inactive: bool,
    pub net_speed: u8,
    pub has_rental_admin: bool,
    pub library_choices: Vec<(LibraryKind, String)>,
}

#[derive(Debug, Clone)]
pub struct LanNodeLayout {
    /// `None` for the main router.
    pub parent: Option<usize>,
    /// Empty for devices.
    pub gateway: String,
    pub device: DeviceLayout,
}

#[derive(Debug, Clone)]
pub enum DeviceLayout {
    Router {
        draft: RouterDraft,
        ports: Vec<Port>,
        forwards: Vec<ForwardLayout>,
    },
    Hub,
    Computer(Box<ComputerDraft>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardLayout {
    pub number: u16,
    pub lan_ip: String,
    pub port: u16,
}
