use std::rc::Rc;

use greyhack_behaviour::{
    DeviceKind, KERNEL_ROUTER, KERNEL_ROUTER_PATH, ServiceId, WIFI_RANGE, calculate_map_distance,
    is_lan_ip, to_library_path,
};
use greyhack_world_modules::Dep;

use crate::storage::{ComputerRepository, RouterRepository};
use crate::systems::computer::hardware::HardwareService;
use crate::systems::{
    FileLookup, LibraryFileService, NetworkLan, NetworkTopology, Startup, UserService,
};
use crate::{
    ComputerId, LanPlace, NetworkId, Node, Result, Router, RouterDraft, RouterId, TablePort,
};

/// Grey Hack `RouterIntrinsics.device_ports`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortLookup {
    /// Missing router/network/device, or an address remote callers may not query.
    Null,
    Unreachable,
    Ports(Vec<TablePort>),
}

impl RouterService {
    pub async fn insert_router_with<L, S>(
        &self,
        draft: &RouterDraft<L, S>,
        network: NetworkId,
        place: Option<&LanPlace>,
        library_id: impl AsyncFn(&L) -> Result<crate::LibraryId>,
    ) -> Result<RouterId> {
        let id = RouterId(
            self.hardware
                .insert_computer_at_with(&draft.computer, network, place, library_id)
                .await?
                .0,
        );
        let password_hash = self.users.register_password(&draft.wifi_password).await?;

        self.router_rows
            .insert_router_row(draft, id, &password_hash)
            .await
    }

    pub async fn find_router(&self, id: RouterId) -> Result<Option<Router>> {
        self.router_rows.find_router(id).await
    }

    pub async fn save_router(&self, router: &Router) -> Result<()> {
        let password_hash = self.users.register_password(&router.wifi_password).await?;

        self.router_rows.save_router(router, &password_hash).await
    }

    pub async fn find_router_at(&self, public_ip: &str) -> Result<Option<Router>> {
        self.router_rows.find_router_at(public_ip).await
    }

    /// Case-insensitive domain lookup.
    pub async fn resolve_domain(&self, domain: &str) -> Result<Option<String>> {
        Ok(self
            .router_rows
            .find_router_of_domain(domain)
            .await?
            .map(|router| router.public_ip))
    }

    /// BSSID matches case-insensitively; ESSID exactly.
    pub async fn find_router_by_wifi(&self, bssid: &str, essid: &str) -> Result<Option<Router>> {
        self.router_rows.find_router_of_wifi(bssid, essid).await
    }

    /// Main router first.
    pub async fn list_routers_in(&self, network: NetworkId) -> Result<Vec<Router>> {
        self.router_rows.list_routers_of(network).await
    }

    /// Grey Hack `NetworkLan.FindRouterLan` search order.
    pub async fn find_lan_router_by_wifi(
        &self,
        network: NetworkId,
        bssid: &str,
        essid: &str,
    ) -> Result<Option<Router>> {
        let Some(lan) = self.lan.build_lan(network).await? else {
            return Ok(None);
        };
        let routers = self.router_rows.list_routers_of(network).await?;

        Ok(lan
            .search_order()
            .into_iter()
            .filter_map(|node| {
                routers
                    .iter()
                    .find(|router| router.id.computer() == lan.node(node).key)
            })
            .find(|router| {
                router.kind == DeviceKind::Router
                    && router.bssid.as_deref() == Some(bssid)
                    && router.essid.as_deref() == Some(essid)
            })
            .cloned())
    }

    /// Main routers only; `wifi_networks` excludes LAN routers.
    pub async fn list_routers_in_range(&self, map: [f32; 2]) -> Result<Vec<Router>> {
        // Expand bounds slightly beyond Wi-Fi range so rounding cannot exclude an in-range router.
        let mut routers = self
            .router_rows
            .list_routers_near(map, WIFI_RANGE + 0.001)
            .await?;

        routers.retain(|router| calculate_map_distance(map, router.map) < WIFI_RANGE);

        Ok(routers)
    }

    pub async fn list_public_addresses(&self) -> Result<Vec<String>> {
        self.router_rows.list_public_addresses().await
    }

    pub async fn find_computer_at(
        &self,
        public_ip: &str,
        lan_ip: &str,
    ) -> Result<Option<ComputerId>> {
        let Some(router) = self.router_rows.find_router_at(public_ip).await? else {
            return Ok(None);
        };

        self.topology.find_device(router.network, lan_ip).await
    }

    /// The file the kernel path links to; a link without a target is none
    /// (`MetaExploitIntrinsics.net_use`).
    pub async fn find_kernel_file(&self, router: RouterId) -> Result<Option<Node>> {
        Ok(self
            .lookup
            .find_file(router.computer(), KERNEL_ROUTER_PATH, true)
            .await?
            .filter(|file| !file.is_symlink()))
    }

    pub async fn find_kernel_library(&self, router: RouterId) -> Result<Option<crate::Library>> {
        match self.find_kernel_file(router).await? {
            Some(file) => self.library_files.find_library_of(&file).await,
            None => Ok(None),
        }
    }

    /// Grey Hack `Router.GetPortVersion`, `Router.GetComputer`.
    pub async fn find_port_service(
        &self,
        router: RouterId,
        lan_ip: &str,
        internal_port: u16,
    ) -> Result<Option<(ServiceId, String)>> {
        let Some(router) = self.router_rows.find_router(router).await? else {
            return Ok(None);
        };
        let computer = if lan_ip == router.local_ip {
            Some(router.id.computer())
        } else {
            self.topology.find_device(router.network, lan_ip).await?
        };
        let Some(computer) = computer else {
            return Ok(None);
        };
        let Some(port) = self
            .computer_rows
            .list_ports(computer)
            .await?
            .into_iter()
            .find(|port| port.number == internal_port)
        else {
            return Ok(None);
        };
        let library = port.service.library();
        let Some(file) = self
            .lookup
            .find_file(computer, &to_library_path(&library), true)
            .await?
        else {
            return Ok(None);
        };

        if !self.startup.is_valid_library(&file, &library).await? {
            return Ok(None);
        }

        Ok(self
            .library_files
            .find_library_of(&file)
            .await?
            .map(|library| (port.service, library.version)))
    }

    /// Grey Hack `RouterIntrinsics.kernel_version`.
    pub async fn read_kernel_version(&self, router: RouterId) -> Result<Option<String>> {
        let Some(file) = self
            .lookup
            .find_file(router.computer(), KERNEL_ROUTER_PATH, true)
            .await?
        else {
            return Ok(None);
        };

        if !file.data().is_some_and(|data| data.is_binary())
            || !self.startup.is_valid_library(&file, KERNEL_ROUTER).await?
        {
            return Ok(None);
        }

        Ok(self
            .library_files
            .find_library_of(&file)
            .await?
            .map(|library| library.version))
    }

    /// Empty without Wi-Fi (`RouterIntrinsics.essid_name`).
    pub async fn read_essid_name(&self, router: RouterId) -> Result<Option<String>> {
        Ok(self
            .find_router(router)
            .await?
            .map(|router| router.essid.unwrap_or_default()))
    }

    /// Empty without Wi-Fi (`RouterIntrinsics.bssid_name`).
    pub async fn read_bssid_name(&self, router: RouterId) -> Result<Option<String>> {
        Ok(self
            .find_router(router)
            .await?
            .map(|router| router.bssid.unwrap_or_default()))
    }

    /// Grey Hack `RouterIntrinsics.used_ports`.
    pub async fn list_visible_table_ports(
        &self,
        router: RouterId,
    ) -> Result<Option<Vec<TablePort>>> {
        if self.find_router(router).await?.is_none() {
            return Ok(None);
        }

        Ok(Some(
            self.lan
                .build_port_table(router)
                .await?
                .into_iter()
                .filter(|port| port.port.visible)
                .collect(),
        ))
    }

    /// Grey Hack `Puertos.GetPuertoInfoRouter`.
    pub async fn find_table_port(
        &self,
        router: RouterId,
        number: i32,
    ) -> Result<Option<TablePort>> {
        if self.find_router(router).await?.is_none() {
            return Ok(None);
        }

        let Ok(number) = u16::try_from(number) else {
            return Ok(None);
        };

        Ok(self
            .lan
            .build_port_table(router)
            .await?
            .into_iter()
            .find(|port| port.number == number))
    }

    /// Remote callers see only addresses listed by the main router (`RouterIntrinsics.device_ports`).
    pub async fn find_device_ports(
        &self,
        router: RouterId,
        address: &str,
        computer: ComputerId,
    ) -> Result<PortLookup> {
        let Some(router_row) = self.find_router(router).await? else {
            return Ok(PortLookup::Null);
        };
        let Some(lan) = self.lan.build_lan(router_row.network).await? else {
            return Ok(PortLookup::Null);
        };
        let Some(host) = self.topology.find_computer(computer).await? else {
            return Ok(PortLookup::Null);
        };
        let remote = host.network != router_row.network;
        let main_ip = &lan.node(lan.root()).local_ip;

        if remote
            && !lan
                .collect_router_lan_addresses(main_ip, false)
                .iter()
                .any(|lan_ip| lan_ip == address)
        {
            return Ok(PortLookup::Null);
        }

        let from = if remote {
            &router_row.local_ip
        } else {
            &host.local_ip
        };

        if !lan.ping(from, address) {
            return Ok(PortLookup::Unreachable);
        }

        let Some(device) = lan.find(address) else {
            return Ok(PortLookup::Null);
        };
        let node = lan.node(device);
        let listable = |port: &crate::Port| is_lan_ip(address) || port.visible;
        let ports = if matches!(node.kind, DeviceKind::Router | DeviceKind::Switch) {
            self.lan
                .build_port_table(RouterId::from_computer(node.key))
                .await?
                .into_iter()
                .filter(|port| listable(&port.port))
                .collect()
        } else {
            self.computer_rows
                .list_ports(node.key)
                .await?
                .into_iter()
                .filter(listable)
                .map(|port| TablePort {
                    number: port.number,
                    lan_ip: address.to_owned(),
                    port,
                })
                .collect()
        };

        Ok(PortLookup::Ports(ports))
    }
}

pub struct RouterService {
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) router_rows: Rc<RouterRepository>,
    pub(crate) hardware: Dep<HardwareService>,
    pub(crate) users: Dep<UserService>,
    pub(crate) startup: Dep<Startup>,
    pub(crate) lookup: Dep<FileLookup>,
    pub(crate) library_files: Dep<LibraryFileService>,
    pub(crate) lan: Dep<NetworkLan>,
    pub(crate) topology: Dep<NetworkTopology>,
}

impl RouterService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            computer_rows,
            router_rows,
            hardware: registry.request(),
            users: registry.request(),
            startup: registry.request(),
            lookup: registry.request(),
            library_files: registry.request(),
            lan: registry.request(),
            topology: registry.request(),
        }
    }
}
