use greyhack_behaviour::{DeviceKind, NetworkKind, is_lan_ip, is_same_subnet};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::ComputerId;
use greyhack_world_creation::NetworkOptions;

use crate::support::generation::address_for_kind;
use crate::support::lan::generate_world;

#[tokio::test]
async fn should_generate_lan_routers_switches_and_hubs() {
    let (world, main_routers) = generate_world().await;
    let mut kinds = std::collections::HashSet::new();

    for main_router in &main_routers {
        assert!(
            main_router.local_ip == "192.168.0.1" || main_router.local_ip == "192.168.1.1",
            "{}",
            main_router.local_ip
        );

        let lan = world
            .modules
            .core
            .networks
            .lan
            .build_lan(main_router.network)
            .await
            .unwrap()
            .unwrap();

        for (id, node) in lan.nodes() {
            if !node.is_device() || id == lan.root() {
                continue;
            }

            kinds.insert(node.kind);

            if node.kind == DeviceKind::Hub {
                assert_eq!(node.local_ip, "");
            } else {
                assert!(is_lan_ip(&node.local_ip), "{}", node.local_ip);
            }
        }
    }

    assert!(kinds.contains(&DeviceKind::Router));
    assert!(kinds.contains(&DeviceKind::Switch));
    assert!(kinds.contains(&DeviceKind::Hub));
}

#[tokio::test]
async fn should_give_computers_gateways_of_their_subnet() {
    let (world, main_routers) = generate_world().await;

    for main_router in &main_routers {
        let lan = world
            .modules
            .core
            .networks
            .lan
            .build_lan(main_router.network)
            .await
            .unwrap()
            .unwrap();

        for (_, node) in lan.nodes() {
            if node.is_device() || node.gateway == "0.0.0.0" {
                continue;
            }

            if node.gateway.is_empty() {
                // Grey Hack gives a hub computer no gateway when no router adopts it.
                continue;
            }

            let gateway = lan.find(&node.gateway).expect("the gateway is in the LAN");

            assert!(
                is_same_subnet(&node.local_ip, &node.gateway),
                "{} uses {}",
                node.local_ip,
                lan.node(gateway).local_ip
            );
        }

        for router in world
            .modules
            .core
            .networks
            .routers
            .list_routers_in(main_router.network)
            .await
            .unwrap()
        {
            let table = world
                .modules
                .core
                .networks
                .lan
                .build_port_table(router.id)
                .await
                .unwrap();
            let config_page = table.first().expect("the configuration page");

            assert_eq!(
                (
                    config_page.number,
                    config_page.port.closed,
                    config_page.port.visible
                ),
                (8080, true, false)
            );

            if !router.is_main() {
                assert_eq!(table.len(), 1, "a LAN router forwards nothing");
            }
        }
    }
}

#[tokio::test]
async fn should_firewall_only_lan_routers_and_switches() {
    let (world, main_routers) = generate_world().await;
    let mut firewalled_count = 0;

    for main_router in &main_routers {
        for router in world
            .modules
            .core
            .networks
            .routers
            .list_routers_in(main_router.network)
            .await
            .unwrap()
        {
            let rules = world
                .modules
                .core
                .networks
                .router_config
                .list_firewall_rules(router.id)
                .await
                .unwrap();

            if router.is_main() {
                assert!(rules.is_empty());
                continue;
            }

            if rules.iter().any(|rule| !rule.allow) {
                firewalled_count += 1;
                assert!(!rules[0].allow, "the DENY rule comes first");
                assert!(rules.iter().skip(1).all(|rule| rule.allow));
            }
        }
    }

    assert!(firewalled_count > 0);
}

#[tokio::test]
async fn should_ping_across_lan_routers_and_only_within_a_switch() {
    let (world, main_routers) = generate_world().await;
    let mut checked_cases = (false, false);

    for main_router in &main_routers {
        let lan = world
            .modules
            .core
            .networks
            .lan
            .build_lan(main_router.network)
            .await
            .unwrap()
            .unwrap();
        let first_computer = lan
            .nodes()
            .find(|(_, node)| !node.is_device() && node.gateway == main_router.local_ip)
            .map(|(_, node)| node.key);
        let Some(source_computer) = first_computer else {
            continue;
        };
        let targets: Vec<(ComputerId, String, bool)> = lan
            .nodes()
            .filter(|(_, node)| !node.is_device() && !node.hidden)
            .filter_map(|(_, node)| {
                let gateway = lan.find(&node.gateway)?;
                let kind = lan.node(gateway).kind;

                (gateway != lan.root() && matches!(kind, DeviceKind::Router | DeviceKind::Switch))
                    .then(|| (node.key, node.local_ip.clone(), kind == DeviceKind::Router))
            })
            .collect();

        for (_, address, is_behind_router) in targets {
            let answers = world
                .modules
                .core
                .networks
                .reach
                .ping(source_computer, &address)
                .await
                .unwrap();

            assert_eq!(answers, is_behind_router, "{address}");

            if is_behind_router {
                checked_cases.0 = true;
            } else {
                checked_cases.1 = true;
            }
        }
    }

    assert_eq!(checked_cases, (true, true));
}

#[tokio::test]
async fn should_need_the_devices_up_to_the_scripts_computer_for_network() {
    let (world, main_routers) = generate_world().await;
    let player = world.handle.player();
    let home_network = world
        .modules
        .core
        .networks
        .topology
        .find_computer(player)
        .await
        .unwrap()
        .unwrap()
        .network;
    let main_router = main_routers
        .iter()
        .find(|main_router| main_router.network != home_network)
        .expect("a network other than the player's");
    let lan = world
        .modules
        .core
        .networks
        .lan
        .build_lan(main_router.network)
        .await
        .unwrap()
        .unwrap();
    let remote_computer = lan
        .nodes()
        .find(|(_, node)| node.kind == DeviceKind::Computer)
        .map(|(_, node)| node.key)
        .expect("the network has a computer");

    let active_before_reboot = world
        .modules
        .core
        .networks
        .reach
        .is_network_active(player, &[remote_computer])
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .processes
        .reboot(main_router.id.computer(), false)
        .await
        .unwrap();

    let active_after_reboot = world
        .modules
        .core
        .networks
        .reach
        .is_network_active(player, &[remote_computer])
        .await
        .unwrap();
    let active_without_devices = world
        .modules
        .core
        .networks
        .reach
        .is_network_active(player, &[])
        .await
        .unwrap();

    assert!(active_before_reboot);
    assert!(!active_after_reboot);
    assert!(active_without_devices);
}

#[tokio::test]
async fn should_draw_the_devices_of_a_fixed_size_network_by_the_games_rule() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    for kind in [
        NetworkKind::Bank,
        NetworkKind::Supermarket,
        NetworkKind::Residential,
    ] {
        let address = address_for_kind(&world.handle.world_seed(), kind);

        world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                public_ip: Some(address.clone()),
                computers: Some(40),
                ..NetworkOptions::default()
            })
            .await
            .unwrap();

        let network = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&address)
            .await
            .unwrap()
            .unwrap()
            .network;
        let lan = world
            .modules
            .core
            .networks
            .lan
            .build_lan(network)
            .await
            .unwrap()
            .unwrap();
        let count = |wanted: DeviceKind| {
            lan.nodes()
                .filter(|(_, node)| !node.is_device() && node.kind == wanted)
                .count()
        };
        let smart_device_count =
            count(DeviceKind::Camera) + count(DeviceKind::Fridge) + count(DeviceKind::Microwave);

        assert!(count(DeviceKind::Camera) <= 6, "{kind:?}");
        assert!(count(DeviceKind::Fridge) <= 1, "{kind:?}");
        assert!(count(DeviceKind::Microwave) <= 1, "{kind:?}");
        assert_eq!(
            count(DeviceKind::Computer) + smart_device_count,
            40,
            "{kind:?}"
        );

        if kind == NetworkKind::Residential {
            assert_eq!(smart_device_count, 0);
        }
    }
}
