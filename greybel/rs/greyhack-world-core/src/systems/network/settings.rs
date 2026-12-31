use std::rc::Rc;

use greyhack_behaviour::NetworkKind;

use crate::storage::{ComputerRepository, RouterRepository};
use crate::systems::NetworkSettings as NetworkSettingsService;
use crate::{ComputerId, Network, NetworkId, Result, RouterId};

impl NetworkSettingsService {
    pub async fn find_network(&self, id: NetworkId) -> Result<Option<Network>> {
        self.router_rows.find_network(id).await
    }

    /// Disabled for nonpayment (`NetworkLan.disabledNetwork`).
    pub async fn is_inactive(&self, computer: ComputerId) -> Result<bool> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(false);
        };

        Ok(self
            .router_rows
            .find_network(row.network)
            .await?
            .is_some_and(|network| network.inactive))
    }

    /// Grey Hack `BankSubs.DisableNetwork`.
    pub async fn disable_network(&self, public_ip: &str, inactive: bool) -> Result<bool> {
        let Some(router) = self.router_rows.find_router_at(public_ip).await? else {
            return Ok(false);
        };

        self.router_rows
            .disable_network(router.network, inactive)
            .await?;

        Ok(true)
    }

    /// Grey Hack `Router.ResetHomeNetwork` when cleared.
    pub async fn set_home_network(&self, public_ip: &str, home: bool) -> Result<bool> {
        let Some(router) = self.router_rows.find_router_at(public_ip).await? else {
            return Ok(false);
        };

        self.router_rows
            .set_home_network(router.network, home)
            .await?;

        Ok(true)
    }

    pub async fn is_home_network(&self, computer: ComputerId) -> Result<bool> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(false);
        };

        Ok(self
            .router_rows
            .find_network(row.network)
            .await?
            .is_some_and(|network| network.home))
    }

    /// Grey Hack `NetworkLan.netSpeed`.
    pub async fn read_net_speed(&self, router: RouterId) -> Result<Option<u8>> {
        let Some(row) = self.router_rows.find_router(router).await? else {
            return Ok(None);
        };

        Ok(self
            .router_rows
            .find_network(row.network)
            .await?
            .map(|network| network.net_speed))
    }

    pub async fn set_network_kind(&self, id: NetworkId, kind: NetworkKind) -> Result<()> {
        self.router_rows.set_network_kind(id, kind).await
    }
}

pub struct NetworkSettings {
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) router_rows: Rc<RouterRepository>,
}

impl NetworkSettings {
    pub(crate) fn new(
        computer_rows: Rc<ComputerRepository>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            computer_rows,
            router_rows,
        }
    }
}
