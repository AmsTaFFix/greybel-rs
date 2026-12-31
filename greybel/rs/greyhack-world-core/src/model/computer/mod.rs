use greyhack_behaviour::{
    DeviceKind, FIRST_SPAWN_PID, NetworkKind, PASSWD_FOLDER, PASSWD_PATH, ServiceId,
};

use crate::RouterId;
use crate::model::{FileSystemDraft, NetworkId, PersonId, User};

pub mod failure;
pub mod filesystem;
pub mod hardware;
pub mod saved_network;
pub mod startup;
pub mod user;

pub use hardware::{
    Cpu, Gpu, HardDisk, Hardware, MinerHardware, Motherboard, NetCard, Part, PowerSupply, Ram,
    STANDARD_DISK_MB, STANDARD_RAM_MB,
};
pub use saved_network::{SavedNetwork, SavedWifiFailure};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComputerId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub user: String,
    pub name: String,
    pub cpu: f32,
    pub ram_mb: f32,
    pub system: bool,
    pub service: Option<ServiceId>,
    pub is_terminal: bool,
}

/// `version` matches the service library version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub number: u16,
    pub service: ServiceId,
    pub version: String,
    pub closed: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortForward {
    pub number: u16,
    pub computer: ComputerId,
    pub lan_ip: String,
    pub port: Port,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanPlace {
    pub parent: ComputerId,
    /// `None` for devices.
    pub router: Option<RouterId>,
    /// Empty for devices.
    pub gateway: String,
}

impl LanPlace {
    #[must_use]
    pub const fn new_device(parent: ComputerId) -> Self {
        Self {
            parent,
            router: None,
            gateway: String::new(),
        }
    }

    #[must_use]
    pub fn new_computer(parent: ComputerId, router: RouterId, gateway: &str) -> Self {
        Self {
            parent,
            router: Some(router),
            gateway: gateway.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Computer {
    pub id: ComputerId,
    pub kind: DeviceKind,
    pub network: NetworkId,
    /// `None` for the network main router (`Device.lanPcInfos`).
    pub parent: Option<ComputerId>,
    /// Main router for generated computers, Wi-Fi/Ethernet router for connected ones; `None` for devices (`Computer.router`).
    pub router: Option<RouterId>,
    /// Empty for devices; hub computers use their adopting router's gateway (`LanPcInfo.gateway`).
    pub gateway: String,
    pub name: String,
    pub local_ip: String,
    pub next_pid: u32,
    pub reboot_end: u64,
    /// `LanPcInfo.isHidden`: never reachable.
    pub is_hidden: bool,
    /// The phone is unreachable while the NPC is not at work (`LanPcInfo.npcOwner`).
    pub npc_owner: Option<PersonId>,
    /// Retained after joining another network (`Computer.tipoRed`).
    pub network_kind: NetworkKind,
    /// Empty on other computers (`PlayerConfigOS.rentalHomeIP`).
    pub rental_home_ip: String,
}

impl Computer {
    #[must_use]
    pub fn is_rebooting(&self, now: u64) -> bool {
        now < self.reboot_end
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputerDraft<L = crate::Library, S = ()> {
    pub kind: DeviceKind,
    /// Player computers receive first-install files.
    pub is_player: bool,
    pub name: String,
    pub local_ip: String,
    pub users: Vec<User>,
    pub processes: Vec<Process>,
    pub ports: Vec<Port>,
    pub next_pid: u32,
    pub filesystem: FileSystemDraft<L>,
    pub hardware: Hardware,
    pub active_users: Vec<String>,
    pub smart: Option<S>,
    pub reboot_end: u64,
    pub is_hidden: bool,
    pub npc_owner: Option<PersonId>,
    /// Uses the destination network kind when `None`.
    pub network_kind: Option<NetworkKind>,
    /// Last entry is the most recent (`ConfigOS.savedNetworks`).
    pub saved_networks: Vec<SavedNetwork>,
    pub rental_home_ip: String,
}

impl<L, S> ComputerDraft<L, S> {
    #[must_use]
    pub fn new(name: &str, local_ip: &str) -> Self {
        Self {
            kind: DeviceKind::Computer,
            is_player: false,
            name: name.to_owned(),
            local_ip: local_ip.to_owned(),
            users: Vec::new(),
            processes: Vec::new(),
            ports: Vec::new(),
            next_pid: FIRST_SPAWN_PID,
            filesystem: FileSystemDraft::new(),
            hardware: Hardware::new_standard(
                STANDARD_RAM_MB,
                STANDARD_DISK_MB,
                &MinerHardware::default(),
                Vec::new(),
            ),
            active_users: Vec::new(),
            smart: None,
            reboot_end: 0,
            is_hidden: false,
            npc_owner: None,
            network_kind: None,
            saved_networks: Vec::new(),
            rental_home_ip: String::new(),
        }
    }

    pub fn write_passwd(&mut self, recreate: bool) {
        self.write_passwd_content(&User::format_passwd(&self.users), recreate);
    }

    pub fn write_initial_passwd(&mut self) {
        self.write_passwd_content(&User::format_initial_passwd(&self.users), false);
    }

    fn write_passwd_content(&mut self, content: &str, recreate: bool) {
        let fs = &mut self.filesystem;
        let passwd_file = fs.find_file(PASSWD_PATH, true);
        let file = match passwd_file {
            Some(file) if User::is_passwd_reusable(fs.node(file).data(), recreate) => file,
            _ => {
                if let Some(file) = passwd_file {
                    fs.remove(file);
                }

                let root = fs.root();
                let etc = match fs.find_folder(PASSWD_FOLDER, true) {
                    Some(etc) => etc,
                    None => fs.add(root, User::new_etc_folder()),
                };

                fs.add(etc, User::new_passwd_file())
            }
        };

        if let Some(data) = fs.node_mut(file).data_mut() {
            data.set_content(content);
        }
    }
}
