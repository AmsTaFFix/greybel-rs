use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{ComputerId, Hardware, MinerHardware, NetCard, RouterId, SavedNetwork};
use greyhack_world_creation::{DeviceLayout, NetworkOptions};

use super::layout::{add_startup_files, create_layout};

pub const LAN_BSSID: &str = "AA:BB:CC:DD:EE:FF";
pub const MAIN_IP: &str = "45.45.45.45";

pub async fn create_world_with_networks() -> (World, RouterId, RouterId) {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let player = world.handle.player();
    let mut home = world
        .modules
        .core
        .networks
        .topology
        .find_router_of(player)
        .await
        .unwrap()
        .unwrap();

    home.map = [0.0, 0.0];
    world
        .modules
        .core
        .networks
        .routers
        .save_router(&home)
        .await
        .unwrap();

    let create_network_options =
        |public_ip: &str, essid: &str, password: &str, x: f32| NetworkOptions {
            public_ip: Some(public_ip.to_owned()),
            essid: Some(essid.to_owned()),
            wifi_password: Some(password.to_owned()),
            position: Some([x, 0.0]),
            ..NetworkOptions::default()
        };
    let alpha = world
        .modules
        .creation
        .network_generation
        .add_network(&create_network_options("8.8.8.8", "alpha", "pw-a", 0.1))
        .await
        .unwrap();
    let bravo = world
        .modules
        .creation
        .network_generation
        .add_network(&create_network_options("9.9.9.9", "bravo", "pw-b", 0.2))
        .await
        .unwrap();

    (world, alpha, bravo)
}

pub async fn create_world_on_lan(
    saved_networks: Vec<SavedNetwork>,
    ethernet: bool,
) -> (World, ComputerId) {
    let mut network = create_layout();

    if let DeviceLayout::Router { draft, .. } = &mut network.nodes[2].device {
        draft.essid = Some("lan".to_owned());
        draft.bssid = Some(LAN_BSSID.to_owned());
        "lan-pw".clone_into(&mut draft.wifi_password);
    }

    if let DeviceLayout::Computer(player) = &mut network.nodes[1].device {
        let cards = vec![
            NetCard {
                active: !ethernet,
                ..NetCard::new(true, false)
            },
            NetCard {
                active: ethernet,
                ..NetCard::new(false, false)
            },
        ];

        player.hardware = Hardware::new_standard(2048, 10_000.0, &MinerHardware::default(), cards);
        player.saved_networks = saved_networks;
        add_startup_files(player);
    }

    let world = World::new(&PlayerOptions {
        network: Some(network),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();
    let player = world.handle.player();

    (world, player)
}

pub fn create_lan_network(password: &str) -> SavedNetwork {
    SavedNetwork {
        bssid: LAN_BSSID.to_owned(),
        essid: "lan".to_owned(),
        password: password.to_owned(),
        public_ip: MAIN_IP.to_owned(),
    }
}

pub async fn gateway(world: &World, computer: ComputerId) -> String {
    world
        .modules
        .core
        .networks
        .topology
        .find_computer(computer)
        .await
        .unwrap()
        .unwrap()
        .gateway
}
