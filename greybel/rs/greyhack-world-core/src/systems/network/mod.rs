use std::rc::Rc;

use greyhack_behaviour::FirewallRule;
use greyhack_world_modules::Dep;

use crate::storage::RouterRepository;
use crate::systems::{
    Dns, NetCardService, NetworkConnect, NetworkLan, NetworkReach, NetworkSettings,
    NetworkTopology, RouterConfig, RouterService,
};
use crate::{
    ComputerId, LanPlace, Network, NetworkDraft, NetworkId, Result, Router, RouterDraft, RouterId,
};

pub mod connect;
pub mod dns;
pub mod gateway;
pub mod generation;
pub mod lan;
pub mod reach;
pub mod router_config;
pub mod routers;
pub mod settings;
pub mod topology;

pub struct NetworkService {
    pub(crate) router_rows: Rc<RouterRepository>,
    pub topology: Dep<NetworkTopology>,
    pub routers: Dep<RouterService>,
    pub lan: Dep<NetworkLan>,
    pub reach: Dep<NetworkReach>,
    pub connect: Dep<NetworkConnect>,
    pub dns: Dep<Dns>,
    pub router_config: Dep<RouterConfig>,
    pub settings: Dep<NetworkSettings>,
    pub net_cards: Dep<NetCardService>,
}

impl NetworkService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            router_rows,
            topology: registry.request(),
            routers: registry.request(),
            lan: registry.request(),
            reach: registry.request(),
            connect: registry.request(),
            dns: registry.request(),
            router_config: registry.request(),
            settings: registry.request(),
            net_cards: registry.request(),
        }
    }
}

impl NetworkService {
    pub async fn clear_port_forwards(&self, router: RouterId) -> Result<()> {
        self.router_rows.clear_port_forwards(router).await
    }

    pub async fn find_network(&self, id: NetworkId) -> Result<Option<Network>> {
        self.router_rows.find_network(id).await
    }

    pub async fn set_net_speed(&self, network: NetworkId, net_speed: u8) -> Result<()> {
        self.router_rows.set_net_speed(network, net_speed).await
    }

    pub async fn disable_network(&self, network: NetworkId, inactive: bool) -> Result<()> {
        self.router_rows.disable_network(network, inactive).await
    }

    pub async fn set_mission_contact(&self, network: NetworkId, contact: &str) -> Result<()> {
        self.router_rows.set_mission_contact(network, contact).await
    }

    pub async fn find_mission_contact(&self, network: NetworkId) -> Result<Option<String>> {
        self.router_rows.find_mission_contact(network).await
    }

    pub async fn insert_network(&self, draft: &NetworkDraft) -> Result<NetworkId> {
        self.router_rows.insert_network(draft).await
    }

    pub async fn remove_network(&self, id: NetworkId) -> Result<()> {
        self.router_rows.remove_network(id).await
    }

    pub async fn find_router(&self, id: RouterId) -> Result<Option<Router>> {
        self.router_rows.find_router(id).await
    }

    pub async fn find_router_at(&self, public_ip: &str) -> Result<Option<Router>> {
        self.router_rows.find_router_at(public_ip).await
    }

    pub async fn list_routers_of(&self, network: NetworkId) -> Result<Vec<Router>> {
        self.router_rows.list_routers_of(network).await
    }

    pub async fn save_router(&self, router: &Router) -> Result<()> {
        self.routers.save_router(router).await
    }

    pub async fn insert_router_with<L, S>(
        &self,
        draft: &RouterDraft<L, S>,
        network: NetworkId,
        place: Option<&LanPlace>,
        library_id: impl AsyncFn(&L) -> Result<crate::LibraryId>,
    ) -> Result<RouterId> {
        self.routers
            .insert_router_with(draft, network, place, library_id)
            .await
    }

    pub async fn insert_port_forward(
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

    pub async fn insert_firewall_rule(&self, router: RouterId, rule: &FirewallRule) -> Result<()> {
        self.router_rows.insert_firewall_rule(router, rule).await
    }

    pub async fn clear_firewall(&self, router: RouterId) -> Result<()> {
        self.router_rows.clear_firewall(router).await
    }
}
