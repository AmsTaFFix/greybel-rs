use std::rc::Rc;

use greyhack_behaviour::{DeviceKind, Lan, LanNode, LanPort};
use greyhack_world_modules::Dep;

use crate::storage::{ComputerRepository, RouterRepository};
use crate::systems::NetworkLan as NetworkLanService;
use crate::{Computer, ComputerId, NetworkId, NpcLookup, Port, Result, Router, RouterId, WorldRef};

/// Grey Hack `Puerto`: `externalPort` forwards to `internalPort` at `lan_ip`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablePort {
    pub number: u16,
    pub lan_ip: String,
    pub port: Port,
}

impl NetworkLanService {
    /// Local ports before forwards (`RouterConfigOS.puertos`).
    pub async fn build_port_table(&self, router: RouterId) -> Result<Vec<TablePort>> {
        let Some(row) = self.computer_rows.find_computer(router.computer()).await? else {
            return Ok(Vec::new());
        };
        let own = self
            .computer_rows
            .list_ports(row.id)
            .await?
            .into_iter()
            .map(|port| TablePort {
                number: port.number,
                lan_ip: row.local_ip.clone(),
                port,
            });
        let forwards = self
            .router_rows
            .list_port_forwards(router)
            .await?
            .into_iter()
            .map(|forward| TablePort {
                number: forward.number,
                lan_ip: forward.lan_ip,
                port: forward.port,
            });

        Ok(own.chain(forwards).collect())
    }

    /// Firewall rules appear only while enabled.
    pub async fn build_lan(&self, network: NetworkId) -> Result<Option<Lan<ComputerId>>> {
        let computers = self.computer_rows.list_computers_in(network).await?;
        let routers = self.router_rows.list_routers_of(network).await?;
        let Some(main) = computers.iter().find(|computer| computer.parent.is_none()) else {
            return Ok(None);
        };
        let mut lan = Lan::new(self.build_lan_node(main, &routers).await?);
        // Insertion order; every device precedes its descendants.
        let mut stack = vec![(main.id, lan.root())];

        while let Some((device, node)) = stack.pop() {
            let mut children = Vec::new();

            for computer in computers
                .iter()
                .filter(|computer| computer.parent == Some(device))
            {
                let child = lan.add(node, self.build_lan_node(computer, &routers).await?);

                children.push((computer.id, child));
            }

            stack.extend(children.into_iter().rev());
        }

        Ok(Some(lan))
    }

    pub async fn build_lan_of(&self, computer: ComputerId) -> Result<Option<Lan<ComputerId>>> {
        match self.computer_rows.find_computer(computer).await? {
            Some(computer) => self.build_lan(computer.network).await,
            None => Ok(None),
        }
    }

    /// NPC smartphones hide when the owner is dead or off work (`LanPcInfo.IsHidden`).
    async fn is_unreachable(&self, computer: &Computer) -> Result<bool> {
        if computer.is_hidden {
            return Ok(true);
        }

        let Some(owner) = computer
            .npc_owner
            .filter(|_| computer.kind == DeviceKind::Smartphone)
        else {
            return Ok(false);
        };

        let state = self
            .npcs
            .find_npc_state(&self.world, NpcLookup::Person(owner))
            .await?;

        Ok(state.is_some_and(|npc| npc.dead || !npc.at_work))
    }

    async fn build_lan_node(
        &self,
        computer: &Computer,
        routers: &[Router],
    ) -> Result<LanNode<ComputerId>> {
        let mut node = LanNode {
            gateway: computer.gateway.clone(),
            hidden: self.is_unreachable(computer).await?,
            ..LanNode::new(computer.id, computer.kind, &computer.local_ip)
        };

        if let Some(router) = routers
            .iter()
            .find(|router| router.id.computer() == computer.id)
        {
            if router.firewall_active {
                node.firewall = self.router_rows.list_firewall_rules(router.id).await?;
            }

            node.ports = self
                .build_port_table(router.id)
                .await?
                .into_iter()
                .map(|port| LanPort {
                    number: port.number,
                    lan_ip: port.lan_ip,
                })
                .collect();
        }

        Ok(node)
    }
}

pub struct NetworkLan {
    pub(crate) world: WorldRef,
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) router_rows: Rc<RouterRepository>,
    pub npcs: Dep<dyn crate::NpcState>,
}

impl NetworkLan {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            npcs: registry.request(),
            computer_rows,
            router_rows,
        }
    }
}
