use crate::systems::RouterService;
use crate::{ComputerId, NetworkId, Result, RouterId};

impl RouterService {
    pub async fn count_port_forwards_to(&self, computer: ComputerId) -> Result<usize> {
        let Some(computer) = self.computer_rows.find_computer(computer).await? else {
            return Ok(0);
        };
        let mut count = 0;

        for router in self.router_rows.list_routers_of(computer.network).await? {
            count += self
                .router_rows
                .list_port_forwards(router.id)
                .await?
                .iter()
                .filter(|forward| forward.computer == computer.id)
                .count();
        }

        Ok(count)
    }

    /// Grey Hack `NetSessionIntrinsics.get_num_portforward` on a router session.
    pub async fn count_router_port_forwards(&self, router: RouterId) -> Result<usize> {
        let computer = router.computer();

        Ok(self.computer_rows.list_ports(computer).await?.len()
            + self.count_port_forwards_to(computer).await?)
    }

    /// Grey Hack `NetworkLan.GetNumConnGateway`.
    pub async fn count_gateway_connections(&self, computer: ComputerId) -> Result<usize> {
        let Some(computer) = self.computer_rows.find_computer(computer).await? else {
            return Ok(0);
        };

        self.count_connections_to(computer.network, &computer.local_ip)
            .await
    }

    /// Grey Hack `NetworkLan.GetNumConnGateway`.
    pub async fn count_router_gateway_connections(&self, router: RouterId) -> Result<usize> {
        let Some(router) = self.router_rows.find_router(router).await? else {
            return Ok(0);
        };

        self.count_connections_to(router.network, &router.local_ip)
            .await
    }

    async fn count_connections_to(&self, network: NetworkId, gateway: &str) -> Result<usize> {
        Ok(self.lan.build_lan(network).await?.map_or(0, |lan| {
            lan.collect_computer_addresses(gateway, false, false).len()
        }))
    }
}
