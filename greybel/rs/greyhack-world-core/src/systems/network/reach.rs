use std::rc::Rc;

use greyhack_behaviour::{DeviceKind, NO_ADDRESS, is_device, is_lan_ip, is_valid_ip};
use greyhack_world_modules::Dep;

use super::lan::TablePort;
use crate::storage::{ComputerRepository, HardwareRepository, RouterRepository};
use crate::systems::{
    NetworkLan, NetworkReach as NetworkReachService, NetworkSettings, NetworkTopology, Startup,
};
use crate::{ComputerId, ConnectionFailure, NetworkId, Result, RouterId, WorldRef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReachFailure {
    BeforeComputer(ConnectionFailure),
    AtComputer {
        target: ComputerId,
        failure: ConnectionFailure,
    },
}

impl ReachFailure {
    fn into_failure(self) -> ConnectionFailure {
        match self {
            Self::BeforeComputer(failure) | Self::AtComputer { failure, .. } => failure,
        }
    }
}

impl From<ConnectionFailure> for ReachFailure {
    fn from(failure: ConnectionFailure) -> Self {
        Self::BeforeComputer(failure)
    }
}

impl NetworkReachService {
    /// Grey Hack `Computer.IsNetworkActive`; terminal computers follow `HelperScript.pendingShell`.
    pub async fn is_network_active(
        &self,
        computer: ComputerId,
        terminal_computers: &[ComputerId],
    ) -> Result<bool> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(false);
        };

        if self.topology.read_public_ip(computer).await? == NO_ADDRESS {
            return Ok(false);
        }

        if !is_device(row.kind) {
            let has_active_card = self
                .hardware_rows
                .list_net_cards(computer)
                .await?
                .iter()
                .any(|card| card.active);

            if !has_active_card || row.gateway.is_empty() || row.gateway == NO_ADDRESS {
                return Ok(false);
            }
        }

        if !self.is_available(computer).await? {
            return Ok(false);
        }

        let main = self
            .topology
            .find_main_router(row.network)
            .await?
            .map(|router| router.id.computer());

        if let Some(main) = main
            && main != computer
            && !self.is_available(main).await?
        {
            return Ok(false);
        }

        for &shell in terminal_computers {
            if shell != computer && Some(shell) != main && !self.is_reachable_through(shell).await?
            {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Non-hub ancestors must be available (`NetworkLan.ReversePing`).
    pub async fn is_reachable_through(&self, computer: ComputerId) -> Result<bool> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(false);
        };

        if !self.is_available(computer).await? {
            return Ok(false);
        }

        let Some(lan) = self.lan.build_lan(row.network).await? else {
            return Ok(true);
        };
        let mut node = lan
            .nodes()
            .find(|(_, node)| node.key == computer)
            .map(|(id, _)| id);

        while let Some(id) = node {
            let entry = lan.node(id);

            if entry.kind != DeviceKind::Hub && !self.is_available(entry.key).await? {
                return Ok(false);
            }

            node = lan.parent(id);
        }

        Ok(true)
    }

    pub async fn listens(&self, computer: ComputerId, port: u16) -> Result<bool> {
        Ok(self
            .computer_rows
            .find_port(computer, port)
            .await?
            .is_some())
    }

    /// Grey Hack `Computer.IsAvailable`.
    pub async fn is_available(&self, computer: ComputerId) -> Result<bool> {
        let reboot_active = self
            .computer_rows
            .find_computer(computer)
            .await?
            .is_none_or(|computer| computer.is_rebooting(self.world.time_seconds()));

        Ok(!reboot_active
            && self
                .startup
                .list_startup_failures(computer)
                .await?
                .is_empty())
    }

    /// Grey Hack `PlayerUtils.ConnectComputer`.
    pub async fn reach(
        &self,
        from: ComputerId,
        address: &str,
        port: u16,
    ) -> Result<Result<ComputerId, ConnectionFailure>> {
        Ok(self
            .reach_with_target(from, address, port)
            .await?
            .map_err(ReachFailure::into_failure))
    }

    /// Retains the reached computer on startup or firewall failure.
    pub async fn reach_with_target(
        &self,
        from: ComputerId,
        address: &str,
        port: u16,
    ) -> Result<Result<ComputerId, ReachFailure>> {
        // The shell's public address is the source (`connect_service`).
        let source = self.topology.read_public_ip(from).await?;

        if is_valid_ip(address) && is_lan_ip(address) {
            return self.reach_lan(from, &source, address, port).await;
        }

        let Some(router) = self
            .network_generation
            .find_or_generate_router(&self.world, address)
            .await?
        else {
            return Ok(Err(ConnectionFailure::UnknownAddress.into()));
        };

        if self.settings.is_inactive(router.computer()).await? {
            return Ok(Err(ConnectionFailure::DisabledNetwork.into()));
        }

        let target = match self.reach_through(router, port, false).await? {
            Ok(target) => target,
            Err(failure) => return Ok(Err(failure)),
        };
        let Some(router) = self.router_rows.find_router(router).await? else {
            return Ok(Err(ConnectionFailure::UnknownAddress.into()));
        };

        if let Some(forward) = self.router_rows.find_port_forward(router.id, port).await?
            && !self
                .computer_rows
                .list_ports(target)
                .await?
                .iter()
                .any(|open| open.service == forward.port.service)
        {
            return Ok(Err(ConnectionFailure::MissingComputerPort(
                forward.port.number,
            )
            .into()));
        }

        Ok(
            match self
                .check_firewall_ping_status(router.network, &source, address, port)
                .await?
            {
                Some(failure) => Err(ReachFailure::AtComputer {
                    target,
                    failure: ConnectionFailure::Lan(failure),
                }),
                None => Ok(target),
            },
        )
    }

    /// Grey Hack `PlayerUtils.ConnectComputerLan`.
    async fn reach_lan(
        &self,
        from: ComputerId,
        source: &str,
        address: &str,
        port: u16,
    ) -> Result<Result<ComputerId, ReachFailure>> {
        let Some(router) = self.router_rows.find_router_at(source).await? else {
            return Ok(Err(ConnectionFailure::RouterUnavailable.into()));
        };
        let Some(lan) = self.lan.build_lan(router.network).await? else {
            return Ok(Err(ConnectionFailure::RouterUnavailable.into()));
        };
        let Some(node) = lan.find(address).filter(|node| !lan.node(*node).hidden) else {
            return Ok(Err(ConnectionFailure::UnknownAddress.into()));
        };
        let node = lan.node(node);
        let target = if matches!(node.kind, DeviceKind::Router | DeviceKind::Switch) {
            match self
                .reach_through(RouterId::from_computer(node.key), port, true)
                .await?
            {
                Ok(target) => target,
                Err(failure) => return Ok(Err(failure)),
            }
        } else if self.listens(node.key, port).await? {
            node.key
        } else {
            return Ok(Err(ConnectionFailure::MissingComputerPort(port).into()));
        };
        let origin = if is_lan_ip(source) {
            source.to_owned()
        } else {
            self.computer_rows
                .find_computer(from)
                .await?
                .map(|computer| computer.local_ip)
                .unwrap_or_default()
        };

        Ok(match lan.firewall_ping_status(&origin, address, port) {
            Some(failure) => Err(ReachFailure::AtComputer {
                target,
                failure: ConnectionFailure::Lan(failure),
            }),
            None => Ok(target),
        })
    }

    /// `lan` (`forceLan`) accepts closed ports.
    async fn reach_through(
        &self,
        router: RouterId,
        number: u16,
        lan: bool,
    ) -> Result<Result<ComputerId, ReachFailure>> {
        let table = self.lan.build_port_table(router).await?;
        let Some(port) = table.iter().find(|port| port.number == number) else {
            return Ok(Err(ConnectionFailure::MissingPort(number).into()));
        };

        if !lan && is_closed(&table, number) {
            return Ok(Err(ConnectionFailure::ClosedPort.into()));
        }

        let Some(router_row) = self.router_rows.find_router(router).await? else {
            return Ok(Err(ConnectionFailure::UnknownAddress.into()));
        };
        let computer = self
            .lan
            .build_lan(router_row.network)
            .await?
            .and_then(|lan| {
                lan.find(&port.lan_ip)
                    .filter(|node| !lan.node(*node).hidden)
                    .map(|node| lan.node(node).key)
            });
        let Some(computer) = computer else {
            return Ok(Err(ConnectionFailure::NoMachineBehindPort(number).into()));
        };

        if !self.listens(computer, port.port.number).await? {
            return Ok(Err(ConnectionFailure::ServiceNotBehindPort(number).into()));
        }

        let failures = self.startup.list_startup_failures(computer).await?;

        Ok(if failures.is_empty() {
            Ok(computer)
        } else {
            Err(ReachFailure::AtComputer {
                target: computer,
                failure: ConnectionFailure::Startup(failures),
            })
        })
    }

    /// Grey Hack `PlayerUtils.FirewallPingStatus`.
    pub async fn check_firewall_ping_status(
        &self,
        network: NetworkId,
        source: &str,
        destination: &str,
        port: u16,
    ) -> Result<Option<greyhack_behaviour::LanFailure>> {
        Ok(match self.lan.build_lan(network).await? {
            Some(lan) => lan.firewall_ping_status(source, destination, port),
            None => None,
        })
    }

    /// Grey Hack `shell.ping`, `NetworkLan.Ping`.
    pub async fn ping(&self, from: ComputerId, address: &str) -> Result<bool> {
        let Some(computer) = self.computer_rows.find_computer(from).await? else {
            return Ok(false);
        };
        let Some(lan) = self.lan.build_lan(computer.network).await? else {
            return Ok(false);
        };

        if !lan.ping(&computer.local_ip, address) {
            return Ok(false);
        }

        if is_lan_ip(address) {
            return match lan.find(address) {
                Some(node) => self.is_available(lan.node(node).key).await,
                None => Ok(false),
            };
        }

        match self
            .network_generation
            .find_or_generate_router(&self.world, address)
            .await?
        {
            Some(router) => self.is_available(router.computer()).await,
            None => Ok(false),
        }
    }
}

/// Compares external port numbers (`Puertos.IsClosed`).
pub fn is_closed(table: &[TablePort], number: u16) -> bool {
    table
        .iter()
        .find(|entry| entry.number == number)
        .is_some_and(|entry| entry.port.closed)
}

pub struct NetworkReach {
    pub(crate) world: WorldRef,
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) router_rows: Rc<RouterRepository>,
    pub(crate) lan: Dep<NetworkLan>,
    pub(crate) topology: Dep<NetworkTopology>,
    pub network_generation: Dep<dyn crate::NetworkGeneration>,
    pub(crate) hardware_rows: Rc<HardwareRepository>,
    pub(crate) startup: Dep<Startup>,
    pub(crate) settings: Dep<NetworkSettings>,
}

impl NetworkReach {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        router_rows: Rc<RouterRepository>,
        hardware_rows: Rc<HardwareRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            network_generation: registry.request(),
            computer_rows,
            router_rows,
            lan: registry.request(),
            topology: registry.request(),
            hardware_rows,
            startup: registry.request(),
            settings: registry.request(),
        }
    }
}
