use greybel_test_support::future::block_on;
use greyhack_behaviour::{DeviceKind, NetworkKind, WorldSeed, derive_kind_for_ip};
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{LanNodeKind, NetworkSnapshot};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_creation::NetworkOptions;
use greyhack_world_missions::find_mission_request;

use super::game::{create_empty_network, join_fixture};

pub const NETWORK_COUNT: usize = 6;

pub const KINDS: [(&str, NetworkKind); 5] = [
    ("Supermercados", NetworkKind::Supermarket),
    ("Bancos", NetworkKind::Bank),
    ("FastFood", NetworkKind::FastFood),
    ("Comisaria", NetworkKind::Police),
    ("Particulares", NetworkKind::Residential),
];

#[derive(Debug, Default, Clone, Copy)]
pub struct GadgetCounts {
    cameras: u32,
    fridges: u32,
    microwaves: u32,
}

impl GadgetCounts {
    pub fn from_kinds<'a>(kinds: impl Iterator<Item = &'a str>) -> Self {
        let mut gadgets = Self::default();

        for kind in kinds {
            match kind {
                "CAMERA" => gadgets.cameras += 1,
                "FRIDGE" => gadgets.fridges += 1,
                "MICROWAVE" => gadgets.microwaves += 1,
                _ => {}
            }
        }

        gadgets
    }

    pub fn has_gadgets(&self) -> bool {
        self.cameras + self.fridges + self.microwaves > 0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct RuleReport {
    cameras_within_limit: bool,
    appliances_within_limit: bool,
    appliances_with_camera: bool,
    no_gadgets: bool,
}

impl RuleReport {
    pub fn evaluate(networks: &[GadgetCounts]) -> Self {
        Self {
            cameras_within_limit: networks.iter().all(|network| network.cameras <= 6),
            appliances_within_limit: networks
                .iter()
                .all(|network| network.fridges <= 1 && network.microwaves <= 1),
            appliances_with_camera: networks
                .iter()
                .all(|network| network.fridges + network.microwaves == 0 || network.cameras > 0),
            no_gadgets: networks.iter().all(|network| !network.has_gadgets()),
        }
    }
}

pub async fn collect_game_networks(client: &TestClient, kind: &str) -> Vec<GadgetCounts> {
    let mut networks = Vec::new();

    for _ in 0..NETWORK_COUNT {
        let network = create_empty_network(client, kind).await;
        let snapshot = join_fixture(client, &network).await;

        assert_eq!(snapshot.kind, kind);
        networks.push(count_game_gadgets(&snapshot));
    }

    networks
}

pub fn count_game_gadgets(snapshot: &NetworkSnapshot) -> GadgetCounts {
    GadgetCounts::from_kinds(snapshot.nodes.iter().filter_map(|node| match &node.node {
        LanNodeKind::Computer(computer) => Some(computer.kind.as_ref()),
        _ => None,
    }))
}

fn has_mission_kind_override(seed: &WorldSeed, address: &str) -> bool {
    [false, true].into_iter().any(|open| {
        find_mission_request(seed, address, open)
            .and_then(|request| request.network_kind())
            .is_some()
    })
}

pub fn generate_greybel_networks(kind: NetworkKind) -> Vec<GadgetCounts> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                block_on(async {
                    let world = World::new(&PlayerOptions::default())
                        .await
                        .expect("a world");
                    let addresses: Vec<String> = (1..=u16::MAX)
                        .map(|n| format!("8.8.{}.{}", n >> 8, n & 0xff))
                        .filter(|address| {
                            derive_kind_for_ip(&world.handle.world_seed(), address) == kind
                        })
                        .filter(|address| {
                            !has_mission_kind_override(&world.handle.world_seed(), address)
                        })
                        .take(NETWORK_COUNT)
                        .collect();
                    let mut networks = Vec::new();

                    for address in addresses {
                        world
                            .modules
                            .creation
                            .network_generation
                            .add_network(&NetworkOptions {
                                public_ip: Some(address.clone()),
                                ..NetworkOptions::default()
                            })
                            .await
                            .expect("a network is generated");

                        let router = world
                            .modules
                            .core
                            .networks
                            .routers
                            .find_router_at(&address)
                            .await
                            .expect("the router is read")
                            .expect("the network has a router");
                        let lan = world
                            .modules
                            .core
                            .networks
                            .lan
                            .build_lan(router.network)
                            .await
                            .expect("the LAN is read")
                            .expect("the network has a LAN");

                        networks.push(GadgetCounts::from_kinds(lan.nodes().filter_map(
                            |(_, node)| match node.kind {
                                DeviceKind::Camera => Some("CAMERA"),
                                DeviceKind::Fridge => Some("FRIDGE"),
                                DeviceKind::Microwave => Some("MICROWAVE"),
                                _ => None,
                            },
                        )));
                    }

                    networks
                })
            })
            .join()
            .expect("the networks are generated")
    })
}
