use std::rc::Rc;

use greyhack_behaviour::{NO_ADDRESS, is_device};
use greyhack_world_modules::Dep;

use crate::storage::{ComputerRepository, RouterRepository};
use crate::systems::{NetworkLan, NetworkTopology as NetworkTopologyService};
use crate::{Computer, ComputerId, NetworkId, Result, Router, RouterId};

impl NetworkTopologyService {
    pub async fn find_computer(&self, id: ComputerId) -> Result<Option<Computer>> {
        self.computer_rows.find_computer(id).await
    }

    pub async fn save_computer(&self, computer: &Computer) -> Result<()> {
        self.computer_rows.save_computer(computer).await
    }

    pub async fn list_devices(&self, router: RouterId) -> Result<Vec<ComputerId>> {
        self.computer_rows.list_computer_ids_of(router).await
    }

    /// Grey Hack `NetworkLan.FindDevice`.
    pub async fn find_device(
        &self,
        network: NetworkId,
        lan_ip: &str,
    ) -> Result<Option<ComputerId>> {
        Ok(self
            .lan
            .build_lan(network)
            .await?
            .and_then(|lan| lan.find(lan_ip).map(|id| lan.node(id).key)))
    }

    pub async fn find_main_router(&self, network: NetworkId) -> Result<Option<Router>> {
        Ok(self
            .router_rows
            .list_routers_of(network)
            .await?
            .into_iter()
            .find(Router::is_main))
    }

    /// `NO_ADDRESS` outside a network.
    pub async fn read_public_ip(&self, computer: ComputerId) -> Result<String> {
        let router = match self.computer_rows.find_computer(computer).await? {
            Some(row) if row.router.is_none() && is_device(row.kind) => {
                self.router_rows
                    .find_router(RouterId::from_computer(computer))
                    .await?
            }
            Some(_) => self.find_router_of(computer).await?,
            None => None,
        };

        Ok(router.map_or_else(|| NO_ADDRESS.to_owned(), |router| router.public_ip))
    }

    /// Grey Hack `Computer.GetRouter`.
    pub async fn find_router_of(&self, computer: ComputerId) -> Result<Option<Router>> {
        let Some(router) = self
            .computer_rows
            .find_computer(computer)
            .await?
            .and_then(|computer| computer.router)
        else {
            return Ok(None);
        };

        self.router_rows.find_router(router).await
    }

    /// Grey Hack `Computer.GetMainRouter`.
    pub async fn find_main_router_of(&self, computer: ComputerId) -> Result<Option<Router>> {
        match self.computer_rows.find_computer(computer).await? {
            Some(computer) => self.find_main_router(computer.network).await,
            None => Ok(None),
        }
    }

    pub async fn read_network_public_ip(&self, network: NetworkId) -> Result<String> {
        Ok(self
            .find_main_router(network)
            .await?
            .map(|router| router.public_ip)
            .unwrap_or_default())
    }
}

pub struct NetworkTopology {
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) router_rows: Rc<RouterRepository>,
    pub(crate) lan: Dep<NetworkLan>,
}

impl NetworkTopology {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            computer_rows,
            router_rows,
            lan: registry.request(),
        }
    }
}
