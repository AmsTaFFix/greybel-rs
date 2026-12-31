use greyhack_behaviour::SAFE_MODE_TERMINAL;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{
    ComputerFailure, NetCard, NetCardFailure, SavedNetwork, SavedWifiFailure, SwitchResult,
};
use greyhack_world_creation::DeviceLayout;

use crate::support::layout::create_layout;
use crate::support::saved_networks::{
    MAIN_IP, create_lan_network, create_world_on_lan, create_world_with_networks, gateway,
};

#[tokio::test]
async fn should_validate_the_player_rental_home_for_ethernet() {
    let mut layout = create_layout();

    for node in &mut layout.nodes {
        if let DeviceLayout::Computer(computer) = &mut node.device
            && computer.is_player
        {
            computer.hardware.net_cards.push(NetCard::new(false, false));
        }
    }

    let world = World::new(&PlayerOptions {
        network: Some(layout),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();
    let player = world.handle.player();
    let connect = || {
        world.modules.core.networks.net_cards.join_ethernet(
            player,
            "root",
            ("eth0", "192.168.1.250", "192.168.1.1"),
            false,
        )
    };
    let result = connect().await.unwrap();

    assert!(matches!(
        result.result,
        SwitchResult::Refusal(ComputerFailure::NetCard(NetCardFailure::NoRentalHome))
    ));

    let mut computer = greybel_test_support::world::read_computer(&world, player).await;

    computer.rental_home_ip = "203.0.113.1".to_owned();

    world
        .modules
        .core
        .networks
        .topology
        .save_computer(&computer)
        .await
        .unwrap();

    let result = connect().await.unwrap();

    assert!(matches!(
        result.result,
        SwitchResult::Refusal(ComputerFailure::NetCard(NetCardFailure::MissingIsp))
    ));
}

#[tokio::test]
async fn should_save_the_network_it_connects_to_by_wifi() {
    let (world, alpha, _) = create_world_with_networks().await;
    let player = world.handle.player();

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(player)
            .await
            .unwrap(),
        []
    );

    world
        .modules
        .core
        .networks
        .net_cards
        .connect_wifi(player, alpha)
        .await
        .unwrap()
        .unwrap();

    let router = world
        .modules
        .core
        .networks
        .routers
        .find_router(alpha)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(player)
            .await
            .unwrap(),
        [SavedNetwork::from_router(&router)]
    );
    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(player)
            .await
            .unwrap()[0],
        SavedNetwork {
            bssid: router.bssid.clone().unwrap(),
            essid: "alpha".to_owned(),
            password: "pw-a".to_owned(),
            public_ip: "8.8.8.8".to_owned(),
        }
    );
}

#[tokio::test]
async fn should_move_a_network_connected_again_to_the_end() {
    let (world, alpha, bravo) = create_world_with_networks().await;
    let player = world.handle.player();

    world
        .modules
        .core
        .networks
        .net_cards
        .connect_wifi(player, alpha)
        .await
        .unwrap()
        .unwrap();
    world
        .modules
        .core
        .networks
        .net_cards
        .connect_wifi(player, bravo)
        .await
        .unwrap()
        .unwrap();

    let list_essids = |saved_networks: Vec<SavedNetwork>| {
        saved_networks
            .into_iter()
            .map(|network| network.essid)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        list_essids(
            world
                .modules
                .core
                .networks
                .net_cards
                .list_saved_networks(player)
                .await
                .unwrap()
        ),
        ["alpha", "bravo"]
    );

    world
        .modules
        .core
        .networks
        .net_cards
        .connect_wifi(player, alpha)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        list_essids(
            world
                .modules
                .core
                .networks
                .net_cards
                .list_saved_networks(player)
                .await
                .unwrap()
        ),
        ["bravo", "alpha"]
    );
}

#[tokio::test]
async fn should_save_the_password_the_router_had_when_connected() {
    let (world, alpha, _) = create_world_with_networks().await;
    let player = world.handle.player();

    world
        .modules
        .core
        .networks
        .net_cards
        .connect_wifi(player, alpha)
        .await
        .unwrap()
        .unwrap();

    let mut router = world
        .modules
        .core
        .networks
        .routers
        .find_router(alpha)
        .await
        .unwrap()
        .unwrap();

    router.wifi_password = "changed".to_owned();
    world
        .modules
        .core
        .networks
        .routers
        .save_router(&router)
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(player)
            .await
            .unwrap()[0]
            .password,
        "pw-a"
    );

    world
        .modules
        .core
        .networks
        .net_cards
        .connect_wifi(player, alpha)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(player)
            .await
            .unwrap(),
        [SavedNetwork::from_router(&router)]
    );
}

#[tokio::test]
async fn should_connect_to_the_most_recent_saved_network_when_the_player_restarts() {
    let (world, player) = create_world_on_lan(vec![create_lan_network("lan-pw")], false).await;

    assert_eq!(gateway(&world, player).await, "192.168.1.1");

    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .reboot_player(false)
            .await
            .unwrap()
    );

    assert_eq!(gateway(&world, player).await, "172.16.3.1");
    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .list_saved_networks(player)
            .await
            .unwrap(),
        [create_lan_network("lan-pw")]
    );
    assert!(
        !world
            .modules
            .core
            .computers
            .processes
            .is_in_safe_mode(player)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_ignore_older_saved_networks_when_the_player_restarts() {
    let older_network = SavedNetwork {
        bssid: "00:00:00:00:00:00".to_owned(),
        essid: "missing".to_owned(),
        password: "x".to_owned(),
        public_ip: "1.2.3.4".to_owned(),
    };
    let (world, player) =
        create_world_on_lan(vec![create_lan_network("lan-pw"), older_network], false).await;

    world
        .modules
        .core
        .computers
        .processes
        .reboot_player(false)
        .await
        .unwrap();

    assert_eq!(gateway(&world, player).await, "192.168.1.1");
}

#[tokio::test]
async fn should_not_connect_by_wifi_when_ethernet_is_active() {
    let (world, player) = create_world_on_lan(vec![create_lan_network("lan-pw")], true).await;

    world
        .modules
        .core
        .computers
        .processes
        .reboot_player(false)
        .await
        .unwrap();

    assert_eq!(gateway(&world, player).await, "192.168.1.1");
}

#[tokio::test]
async fn should_not_connect_by_wifi_in_safe_mode_and_start_the_safe_terminal() {
    let (world, player) = create_world_on_lan(vec![create_lan_network("lan-pw")], false).await;

    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .reboot_player(true)
            .await
            .unwrap()
    );

    assert_eq!(gateway(&world, player).await, "192.168.1.1");
    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .is_in_safe_mode(player)
            .await
            .unwrap()
    );

    let terminal = world
        .modules
        .core
        .computers
        .processes
        .list_processes(player)
        .await
        .unwrap()
        .into_iter()
        .find(|process| process.name == SAFE_MODE_TERMINAL)
        .expect("the safe-mode terminal");

    assert_eq!(
        (
            terminal.user.as_str(),
            terminal.cpu,
            terminal.ram_mb,
            terminal.system,
            terminal.is_terminal,
        ),
        ("root", 0.0, 0.1, true, true)
    );
}

#[tokio::test]
async fn should_leave_safe_mode_on_the_next_normal_restart() {
    let (world, player) = create_world_on_lan(vec![create_lan_network("lan-pw")], false).await;

    world
        .modules
        .core
        .computers
        .processes
        .reboot_player(true)
        .await
        .unwrap();
    world
        .modules
        .core
        .computers
        .processes
        .reboot_player(false)
        .await
        .unwrap();

    assert!(
        !world
            .modules
            .core
            .computers
            .processes
            .is_in_safe_mode(player)
            .await
            .unwrap()
    );
    assert_eq!(gateway(&world, player).await, "172.16.3.1");
}

#[tokio::test]
async fn should_refuse_a_saved_network_in_the_games_order() {
    let (world, player) = create_world_on_lan(vec![create_lan_network("other")], false).await;

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .auto_connect_wifi()
            .await
            .unwrap(),
        Err(SavedWifiFailure::IncorrectPassword)
    );

    world
        .modules
        .core
        .networks
        .settings
        .disable_network(MAIN_IP, true)
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .auto_connect_wifi()
            .await
            .unwrap(),
        Err(SavedWifiFailure::NonPayment)
    );
    assert_eq!(gateway(&world, player).await, "192.168.1.1");

    // Saved LAN routers are resolved through their saved public address, not as main routers.
    let (world, _) = create_world_on_lan(
        vec![SavedNetwork {
            public_ip: "1.2.3.4".to_owned(),
            ..create_lan_network("lan-pw")
        }],
        false,
    )
    .await;

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .auto_connect_wifi()
            .await
            .unwrap(),
        Err(SavedWifiFailure::UnknownRouter)
    );

    let (world, _) = create_world_on_lan(
        vec![SavedNetwork {
            bssid: "11:11:11:11:11:11".to_owned(),
            public_ip: "1.2.3.4".to_owned(),
            ..create_lan_network("lan-pw")
        }],
        false,
    )
    .await;

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .auto_connect_wifi()
            .await
            .unwrap(),
        Err(SavedWifiFailure::UnknownRouter)
    );
}

#[tokio::test]
async fn should_only_enable_wifi_without_a_saved_network() {
    let (world, player) = create_world_on_lan(Vec::new(), true).await;

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .auto_connect_wifi()
            .await
            .unwrap(),
        Ok(())
    );
    assert!(
        world
            .modules
            .core
            .networks
            .net_cards
            .find_active_net_card(player)
            .await
            .unwrap()
            .unwrap()
            .wifi
    );
    assert_eq!(gateway(&world, player).await, "192.168.1.1");
}

#[tokio::test]
async fn should_refuse_a_saved_network_without_a_wlan0_card() {
    let mut network = create_layout();

    if let DeviceLayout::Computer(player) = &mut network.nodes[1].device {
        player.saved_networks = vec![create_lan_network("lan-pw")];
    }

    let world = World::new(&PlayerOptions {
        network: Some(network),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .networks
            .net_cards
            .auto_connect_wifi()
            .await
            .unwrap(),
        Err(SavedWifiFailure::NoWlan0)
    );
}

#[tokio::test]
async fn should_start_the_safe_terminal_when_the_startup_checks_fail() {
    let (world, player) = create_world_on_lan(vec![create_lan_network("lan-pw")], false).await;

    assert!(
        world
            .modules
            .core
            .computers
            .startup
            .list_startup_failures(player)
            .await
            .unwrap()
            .is_empty()
    );

    let kernel = world
        .modules
        .core
        .files
        .lookup
        .find_file(player, "/boot/System.map", false)
        .await
        .unwrap()
        .expect("a startup file");

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&kernel)
        .await
        .unwrap();
    world
        .modules
        .core
        .computers
        .processes
        .reboot_player(false)
        .await
        .unwrap();

    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .is_in_safe_mode(player)
            .await
            .unwrap()
    );
    assert_eq!(gateway(&world, player).await, "192.168.1.1");
}
