pub(crate) mod computer;
mod filesystem;
pub mod lan;
pub(crate) mod network;
pub(crate) mod random_content;
mod repository;

pub use computer::{assign_player_libraries, generate_router_computer};
pub use filesystem::{add_player_libraries, build_filesystem};
use greyhack_behaviour::{LibraryKind, NetworkKind, ROOT_USER, Rng, SYSTEM_PROCESSES};
use greyhack_world_core::{MinerHardware, Process};
use greyhack_world_libraries::{Library, LibraryGeneration as _};
pub use lan::{ComputerPlan, DevicePlan, LanPlan, ServicePlan};
pub use network::WifiGenerator;
pub use repository::RepositoryDraft;

pub(crate) fn generate_library_version(rng: &mut Rng) -> String {
    let minor = rng.draw_in_range(0, 3);

    format!("1.{minor}.0")
}

#[must_use]
pub fn generate_kernel_router(rng: &mut Rng) -> Box<Library> {
    let version = generate_library_version(rng);

    Box::new(Library::generate(rng, LibraryKind::KernelRouter, &version))
}

#[must_use]
pub fn create_system_processes() -> Vec<Process> {
    SYSTEM_PROCESSES
        .into_iter()
        .map(|(pid, name, ram_mb)| Process {
            pid,
            user: ROOT_USER.to_owned(),
            name: name.to_owned(),
            cpu: 0.0,
            ram_mb,
            system: true,
            service: None,
            is_terminal: false,
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct NetworkOptions {
    pub public_ip: Option<String>,
    pub kind: Option<NetworkKind>,
    pub allow_missions: bool,
    pub essid: Option<String>,
    pub wifi_password: Option<String>,
    pub domain: Option<String>,
    pub position: Option<[f32; 2]>,
    pub computers: Option<u32>,
}

impl Default for NetworkOptions {
    fn default() -> Self {
        Self {
            public_ip: None,
            kind: None,
            allow_missions: true,
            essid: None,
            wifi_password: None,
            domain: None,
            position: None,
            computers: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ComputerOptions {
    pub name: Option<String>,
    pub lan_ip: Option<String>,
    pub root_password: Option<String>,
    pub users: Option<Vec<(String, String)>>,
    pub services: Option<Vec<String>>,
    pub is_switch: bool,
    pub miner_hardware: MinerHardware,
}

impl ComputerOptions {
    #[must_use]
    pub fn new_primary(kind: NetworkKind) -> Self {
        Self {
            services: Some(
                greyhack_behaviour::primary_services(kind)
                    .iter()
                    .map(|service| (*service).to_owned())
                    .collect(),
            ),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn from_kind(kind: NetworkKind, primary: bool) -> Self {
        if primary {
            Self::new_primary(kind)
        } else {
            Self::default()
        }
    }
}
