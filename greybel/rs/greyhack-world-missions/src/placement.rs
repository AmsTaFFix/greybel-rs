//! Grey Hack `NetworkLan.ConfigureMissions`, `NetworkLan.CreateMission`, `NetworkLan.ConfigureChainMission`.

use greyhack_behaviour::{
    FirewallRule, MissionKind, WorldSeed, find_ip_group, is_valid_ip, select_mission_for_group,
};

use crate::group::build_group_mission;
use crate::model::{FirewallAction, FirewallItem, FirewallMatch, ItemKind, Mission, PreGenNpc};

/// Grey Hack `NetworkLan.missionParts[indexIp]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionRequest {
    /// Grey Hack `NetworkLan.groupIPs`.
    pub group: Vec<String>,
    pub index: usize,
    /// Grey Hack `MissionGen.GetMissionSeed`.
    pub seed: i32,
    pub part: Mission,
}

impl MissionRequest {
    pub fn kind(&self) -> MissionKind {
        self.part.kind
    }

    /// Grey Hack `NetworkLan.ConfigureChainMission`/`CreateMission`.
    pub fn is_chain(&self) -> bool {
        self.index > 0 || self.kind().is_procedural() || self.kind() == MissionKind::Secret
    }

    /// Grey Hack `ConfigureChainMission` of a zero-day mission.
    pub fn needs_reachable_computers(&self) -> bool {
        self.is_chain() && self.kind() == MissionKind::ZeroDay
    }

    /// Grey Hack `NetworkLan.CreateMission`; later networks draw from the mission seed.
    pub fn uses_network_generator(&self) -> bool {
        self.index == 0
    }

    /// Grey Hack `NetworkLan.NetworkLan`: `SetTipoRed` to the first computer's `tipoRed` on later chain networks.
    pub fn network_kind(&self) -> Option<greyhack_behaviour::NetworkKind> {
        if self.index == 0 {
            return None;
        }

        self.part
            .computers
            .first()
            .and_then(|computer| computer.network_kind)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub local_ip: String,
    /// Index into the computers of the part.
    pub computer_index: usize,
    /// Grey Hack `NetworkLan.GetMissionNpcReplacementIndex`: draw picking the account the mission NPC replaces.
    pub replacement_draw: Option<f64>,
    /// Grey Hack `NetworkLan.IsMissionNpcAlreadyInLan`.
    pub npc_in_lan: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MissionPlacement {
    pub request: MissionRequest,
    pub assignments: Vec<Assignment>,
    /// Grey Hack `NetworkLan.GetLocalIPsIdx`, in mission order.
    pub local_ips: Vec<String>,
    /// Grey Hack `LanPcInfo.website`: (computer, text) for computers given the http service.
    pub websites: Vec<(String, String)>,
}

impl MissionPlacement {
    pub fn npcs(&self) -> &[PreGenNpc] {
        &self.request.part.pre_gen_npcs
    }

    pub fn assignment_at(&self, local_ip: &str) -> Option<&Assignment> {
        self.assignments
            .iter()
            .find(|assignment| assignment.local_ip == local_ip)
    }

    /// Grey Hack `NetworkLan.ConfigurePendingFwItems`: all items so far are re-added after each computer.
    pub fn firewall_rules(&self) -> Vec<FirewallRule> {
        if !self.request.is_chain() {
            return Vec::new();
        }

        let mut queue: Vec<&FirewallItem> = Vec::new();
        let mut rules = Vec::new();

        for computer in &self.request.part.computers {
            for item in &computer.items {
                if let ItemKind::Firewall(firewall) = &item.kind {
                    queue.push(firewall);
                }
            }

            rules.extend(
                queue
                    .iter()
                    .map(|firewall| build_firewall_rule(firewall, &self.request.group)),
            );
        }

        rules
    }
}

/// Grey Hack `HwFirewallRule.HwFirewallRule`.
fn build_firewall_rule(item: &FirewallItem, group: &[String]) -> FirewallRule {
    let resolve_address = |status: FirewallMatch, index: i32| {
        if status == FirewallMatch::Any {
            return None;
        }

        usize::try_from(index)
            .ok()
            .and_then(|index| group.get(index))
            .filter(|address| is_valid_ip(address))
            .cloned()
    };

    FirewallRule {
        allow: item.action == FirewallAction::Allow,
        port: (item.status_port == FirewallMatch::Single)
            .then(|| u16::try_from(item.port).ok().filter(|port| *port > 0))
            .flatten(),
        source: resolve_address(item.status_source_ip, item.pc_index_source_ip),
        destination: resolve_address(item.status_dest_ip, item.pc_index_dest_ip),
    }
}

/// Grey Hack `NetworkLan.ConfigureMissions`; `zero_day_open` is `ZeroDaySystem.IsRumorTime`.
pub fn find_mission_request(
    seed: &WorldSeed,
    public_ip: &str,
    zero_day_open: bool,
) -> Option<MissionRequest> {
    let group = find_ip_group(seed, public_ip)?;
    let (kind, index) = select_mission_for_group(seed, &group)?;
    let mission = build_group_mission(seed, &group, kind, index, zero_day_open)?;
    let part_index = group.iter().position(|address| address == public_ip)?;
    let part = mission.parts.into_iter().nth(part_index)?;

    Some(MissionRequest {
        group,
        index: part_index,
        seed: mission.seed,
        part,
    })
}

/// Grey Hack `NetworkLan.CreateMission`; `available_local_ips` is in `NetworkLan.GetAllComputers` order and
/// `draw_network_index` is the network generator's draw.
pub fn assign_computers(
    request: &MissionRequest,
    mut available_local_ips: Vec<String>,
    mut draw_network_index: impl FnMut(usize) -> usize,
) -> Vec<Assignment> {
    let mut random = mono_random::Random::new(request.seed);
    let mut assignments: Vec<Assignment> = Vec::new();
    let mut placed_npcs: Vec<i32> = Vec::new();

    for (index, computer) in request.part.computers.iter().enumerate() {
        if available_local_ips.is_empty() {
            break;
        }

        let available_index = if request.uses_network_generator() {
            draw_network_index(available_local_ips.len())
        } else {
            random.next_below(available_local_ips.len())
        };
        let local_ip = available_local_ips.remove(available_index);
        let npc = computer.clone_npc_pc_idx;
        let replacement_draw = (npc >= 0).then(|| random.next_double());

        assignments.push(Assignment {
            local_ip,
            computer_index: index,
            replacement_draw,
            npc_in_lan: npc >= 0 && placed_npcs.contains(&npc),
        });

        if npc >= 0 {
            placed_npcs.push(npc);
        }
    }

    assignments
}
