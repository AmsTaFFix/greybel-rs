use std::rc::Rc;

use greyhack_behaviour::FirewallRule;

use crate::storage::RouterRepository;
use crate::systems::RouterConfig as RouterConfigService;
use crate::{ComputerId, PortForward, Result, RouterId};

impl RouterConfigService {
    pub async fn list_port_forwards(&self, router: RouterId) -> Result<Vec<PortForward>> {
        self.router_rows.list_port_forwards(router).await
    }

    pub async fn find_port_forward(
        &self,
        router: RouterId,
        number: u16,
    ) -> Result<Option<PortForward>> {
        self.router_rows.find_port_forward(router, number).await
    }

    pub async fn forward_port(
        &self,
        router: RouterId,
        number: u16,
        computer: ComputerId,
        port: u16,
    ) -> Result<bool> {
        self.router_rows
            .insert_port_forward(router, number, computer, port)
            .await
    }

    pub async fn list_firewall_rules(&self, router: RouterId) -> Result<Vec<FirewallRule>> {
        self.router_rows.list_firewall_rules(router).await
    }

    pub async fn add_firewall_rule(&self, router: RouterId, rule: &FirewallRule) -> Result<()> {
        self.router_rows.insert_firewall_rule(router, rule).await
    }

    pub async fn clear_firewall(&self, router: RouterId) -> Result<()> {
        self.router_rows.clear_firewall(router).await
    }
}

pub struct RouterConfig {
    pub(crate) router_rows: Rc<RouterRepository>,
}

impl RouterConfig {
    pub(crate) fn new(router_rows: Rc<RouterRepository>) -> Self {
        Self { router_rows }
    }
}
