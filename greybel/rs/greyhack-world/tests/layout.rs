use greyhack_behaviour::{DeviceKind, FileData, PermissionSet, ROOT_USER, parse_date};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{NodeDraft, WorldError};
use greyhack_world_creation::DeviceLayout;

use crate::support::layout::create_layout;

#[tokio::test]
async fn should_build_the_players_network_as_laid_out() {
    let world = World::new(&PlayerOptions {
        network: Some(create_layout()),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();
    let player = world
        .modules
        .core
        .networks
        .topology
        .find_computer(world.handle.player())
        .await
        .unwrap()
        .unwrap();
    let lan = world
        .modules
        .core
        .networks
        .lan
        .build_lan(player.network)
        .await
        .unwrap()
        .unwrap();
    let order: Vec<(DeviceKind, String)> = lan
        .search_order()
        .into_iter()
        .map(|id| (lan.node(id).kind, lan.node(id).local_ip.clone()))
        .collect();
    let main_router = world
        .modules
        .core
        .networks
        .topology
        .find_main_router(player.network)
        .await
        .unwrap()
        .unwrap();
    let forwards: Vec<(u16, String, u16)> = world
        .modules
        .core
        .networks
        .router_config
        .list_port_forwards(main_router.id)
        .await
        .unwrap()
        .into_iter()
        .map(|forward| (forward.number, forward.lan_ip, forward.port.number))
        .collect();

    assert_eq!(
        (player.local_ip.as_str(), main_router.public_ip.as_str()),
        ("192.168.1.6", "45.45.45.45")
    );
    assert_eq!(
        order,
        [
            (DeviceKind::Router, "192.168.1.1".to_owned()),
            (DeviceKind::Computer, "192.168.1.6".to_owned()),
            (DeviceKind::Router, "172.16.3.1".to_owned()),
            (DeviceKind::Computer, "172.16.3.7".to_owned()),
            (DeviceKind::Hub, String::new()),
            (DeviceKind::Computer, "172.16.3.9".to_owned()),
        ]
    );
    assert_eq!(forwards, [(2222, "172.16.3.7".to_owned(), 22)]);
}

#[tokio::test]
async fn should_keep_mirrored_computers_exact_library_contents() {
    use greyhack_behaviour::{LibraryKind, Rng};
    use greyhack_world_libraries::{ComputerDraft, Library, LibraryGeneration};

    let mut network = create_layout();
    let expected_player = Library::generate(&mut Rng::new(918_273), LibraryKind::Crypto, "1.0.7");
    let expected_npc = Library::generate(&mut Rng::new(456_789), LibraryKind::Crypto, "1.0.8");
    let add_crypto = |draft: &mut ComputerDraft, library: Library| {
        let root = draft.filesystem.root();
        let lib = draft.filesystem.add(
            root,
            NodeDraft::new_folder("lib", ROOT_USER, PermissionSet::from_folder_flag(true)),
        );
        let mut crypto = NodeDraft::new_file(
            "crypto.so",
            ROOT_USER,
            PermissionSet::from_folder_flag(false),
            FileData::from_library_size(0),
        );

        crypto.library = Some(Box::new(library));
        draft.filesystem.add(lib, crypto);
    };
    let DeviceLayout::Computer(player) = &mut network.nodes[1].device else {
        panic!("the second node is the player")
    };

    add_crypto(player, expected_player.clone());

    let DeviceLayout::Computer(npc) = &mut network.nodes[3].device else {
        panic!("the fourth node is an NPC")
    };

    add_crypto(npc, expected_npc.clone());
    network.library_choices = vec![(LibraryKind::Crypto, "1.0.0".to_owned())];

    let world = World::new(&PlayerOptions {
        network: Some(network),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();

    assert_eq!(
        world
            .modules
            .libraries
            .generator
            .full_file_library(world.player(), "/lib/crypto.so", false)
            .await
            .unwrap(),
        Some(expected_player)
    );

    let network = world
        .modules
        .core
        .networks
        .topology
        .find_computer(world.player())
        .await
        .unwrap()
        .unwrap()
        .network;
    let npc = world
        .modules
        .core
        .computers
        .list_computers_in(network)
        .await
        .unwrap()
        .into_iter()
        .find(|computer| computer.local_ip == "172.16.3.7")
        .unwrap();

    assert_eq!(
        world
            .modules
            .libraries
            .generator
            .full_file_library(npc.id, "/lib/crypto.so", false)
            .await
            .unwrap(),
        Some(expected_npc)
    );
}

#[tokio::test]
async fn should_refuse_a_layout_with_a_computer_under_no_device() {
    let mut network = create_layout();

    network.nodes[1].parent = None;

    let error = World::new(&PlayerOptions {
        network: Some(network),
        ..PlayerOptions::default()
    })
    .await
    .err();

    assert!(matches!(error, Some(WorldError::Layout(_))), "{error:?}");
}

#[tokio::test]
async fn should_refuse_a_layout_without_the_players_computer() {
    let mut network = create_layout();

    if let DeviceLayout::Computer(draft) = &mut network.nodes[1].device {
        draft.is_player = false;
    }

    let error = World::new(&PlayerOptions {
        network: Some(network),
        ..PlayerOptions::default()
    })
    .await
    .err();

    assert!(matches!(error, Some(WorldError::Layout(_))), "{error:?}");
}

#[tokio::test]
async fn should_save_a_laid_out_networks_administrator() {
    let mut network = create_layout();

    network.admin = Some(greyhack_behaviour::NetworkAdmin {
        intelligence: 10,
        pc_experience: 10,
        work_performance: greyhack_behaviour::WorkPerformance::Excellent,
        dead_or_fired: false,
    });

    let mut world = World::new(&PlayerOptions {
        network: Some(network),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();
    let player = world
        .modules
        .core
        .networks
        .topology
        .find_computer(world.handle.player())
        .await
        .unwrap()
        .unwrap();
    let database = greybel_test_support::world::save_copy(&mut world).await;
    let restored_world = World::load(&database).await.unwrap();

    assert!(
        restored_world
            .modules
            .npcs
            .jobs
            .has_super_admin(player.network)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_keep_the_dates_of_a_laid_out_file_system_with_absolute_dates() {
    let date = parse_date("05/Mar/2026 - 14:07");
    let mut dated_timestamps = Vec::new();

    for use_absolute_dates in [false, true] {
        let mut network = create_layout();
        let DeviceLayout::Computer(server) = &mut network.nodes[3].device else {
            panic!("a computer");
        };
        let mut file = NodeDraft::new_file(
            "dated",
            ROOT_USER,
            PermissionSet::from_folder_flag(false),
            FileData::from_text("date"),
        );

        file.timestamp = date;

        let root = server.filesystem.root();

        server.filesystem.add(root, file);

        if use_absolute_dates {
            server.filesystem = std::mem::take(&mut server.filesystem).with_absolute_dates();
        }

        let world = World::new(&PlayerOptions {
            network: Some(network),
            ..PlayerOptions::default()
        })
        .await
        .unwrap();
        let computer = world
            .modules
            .core
            .networks
            .routers
            .find_computer_at("45.45.45.45", "172.16.3.7")
            .await
            .unwrap()
            .unwrap();
        let node = world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/dated", false)
            .await
            .unwrap()
            .unwrap();

        dated_timestamps.push(node.timestamp);
    }

    assert!(
        dated_timestamps[0] < date,
        "the template shift ages the file"
    );
    assert_eq!(dated_timestamps[1], date);
}
