use greybel_test_support::game::headless::Game;
use greyhack_behaviour::{Requirement, Reward};
use greyhack_test_support_client::protocol::test_support::LanNodeKind;

use crate::support::game::{
    connect_test_client, create_dual_service_network, create_router_ssh_network,
    create_router_ssh_network_with_kind, create_ssh_network, create_ssh_network_with_kind,
    join_fixture, join_network, setup_player,
};
use crate::support::metaxploit::{
    build_fixture_weakness, build_overflow_script, collect_player_libraries,
    collect_router_libraries, find_computer_library, find_router_library, find_weakness,
    resolve_fixture_reply_weakness,
};
use crate::support::mirror::parse_library;
use crate::support::parity::{
    assert_success, collect_game_outcomes, collect_snapshot_outcomes, compare_in_any_user,
    compare_in_real_time, compare_in_snapshot, compare_pair_in_snapshot, compare_pair_with_label,
    compare_with_label, without_users,
};
use crate::support::remote::{
    build_fixture_account, create_rshell_server_network, create_rshell_server_network_at,
    format_script_string,
};

#[tokio::test]
async fn should_match_intrinsics_for_metaxploit_library_discovery() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;

    client.install_library("", "crypto.so", 0).await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let player = snapshot
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            greyhack_test_support_client::protocol::test_support::LanNodeKind::Computer(
                computer,
            ) if computer.player => Some(computer),
            _ => None,
        })
        .unwrap();

    assert_eq!(player.active_net_card, "WIFI");

    let mut scripts = vec![
        "mx = include_lib(\"/lib/metaxploit.so\"); print typeof(mx); print mx.load(\"/lib/missing.so\")"
            .to_owned(),
    ];

    for file in player.files.iter().filter(|file| {
        matches!(file.path.as_str(), "/lib/metaxploit.so" | "/lib/crypto.so")
            && parse_library(&file.content).is_some()
    }) {
        let library = parse_library(&file.content).unwrap();
        let zone = &library.zones[0];
        let script = format!(
            "mx = include_lib(\"/lib/metaxploit.so\"); lib = mx.load(\"{}\"); print [typeof(lib), lib.lib_name, lib.version]; print mx.scan(lib); print mx.scan_address(lib, \"{}\"); print mx.scan_address(lib, \"0xBAD\")",
            file.path, zone.address
        );

        scripts.push(script);
    }

    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_snapshot_outcomes(&scripts, &user, &snapshot);

    let actual_outcomes = collect_game_outcomes(&client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes);
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_metaxploit_net_use() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let account = build_fixture_account(&network, "ssh", "ssh", true);
    let forwarded_port = account.port;
    let snapshot = join_fixture(&client, &network).await;
    let mut targets = snapshot
        .nodes
        .iter()
        .filter_map(|node| match &node.node {
            LanNodeKind::Router(router) => parse_library(&router.kernel_content)
                .is_some()
                .then(|| (node.local_ip.clone(), 0)),
            LanNodeKind::Computer(computer) => computer
                .ports
                .iter()
                .filter(|port| !port.is_closed)
                .find(|port| {
                    let path = format!("/lib/lib{}.so", port.service);

                    computer
                        .files
                        .iter()
                        .any(|file| file.path == path && parse_library(&file.content).is_some())
                })
                .map(|port| (node.local_ip.clone(), port.number)),
            LanNodeKind::Hub => None,
        })
        .collect::<Vec<_>>();

    targets.push((snapshot.public_ip.clone(), forwarded_port));

    let targets = targets
        .iter()
        .map(|(ip, port)| format!("[\"{ip}\", {port}]"))
        .collect::<Vec<_>>()
        .join(", ");
    let computer_ip = snapshot
        .nodes
        .iter()
        .find(|node| matches!(node.node, LanNodeKind::Computer(_)))
        .expect("a computer in the network")
        .local_ip
        .clone();
    let scripts = [
        "pc = get_shell.host_computer; print [pc.active_net_card, pc.public_ip, pc.local_ip, pc.network_gateway, pc.is_network_active]".to_owned(),
        format!("mx = include_lib(\"/lib/metaxploit.so\")\nfor target in [{targets}]\n  session = mx.net_use(target[0], target[1]); print [target, typeof(session)]\n  if typeof(session) == \"NetSession\" then\n    lib = session.dump_lib; print [lib.lib_name, lib.version]\n  end if\nend for"),
        format!("mx = include_lib(\"/lib/metaxploit.so\"); print mx.net_use(\"bad\", 22); print mx.net_use(\"{computer_ip}\", 9999); print mx.net_use(\"10.0.0.1\", 22); print mx.net_use(\"{}\", 9999)", snapshot.public_ip),
    ];
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_snapshot_outcomes(&scripts, &user, &snapshot);

    let actual_outcomes = collect_game_outcomes(&client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes);
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_metaxploit_argument_errors() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = client.network_state().await.unwrap();
    let scripts = vec![
        "mx = include_lib(\"/lib/metaxploit.so\"); print [rshell_client(1, \"bad\", 1222, \"x\"), mx.rshell_client(1, 1222, \"x\"), mx.rshell_client(\"bad\", \"x\", \"x\"), rshell_server(1), rshell_remove(1), sniffer(1)]".to_owned(),
        "mx = include_lib(\"/lib/metaxploit.so\"); print [net_use(1, \"bad\", 22), mx.net_use(1, 22), mx.net_use(\"bad\", \"x\")]; lib = mx.load(\"/lib/metaxploit.so\"); print [mx.scan(1), mx.scan_address(1, \"0x0\"), mx.scan_address(lib, 1)]".to_owned(),
        "get_shell.host_computer.File(\"/lib/init.so\").delete; print include_lib(\"/lib/metaxploit.so\").rshell_server".to_owned(),
    ];

    compare_with_label(&client, &user, &snapshot, "argument-errors", &scripts).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_metaxploit_ssh_guards() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_dual_service_network(&client).await;
    let account = build_fixture_account(&network, "dual", "ssh", true);
    let address = network.public_ip.clone();
    let port = account.port;
    let password = account.root_password;
    let snapshot = join_fixture(&client, &network).await;
    let connect_script =
        format!("get_shell.connect_service(\"{address}\", {port}, \"root\", \"{password}\")");
    let config = format_script_string(
        "{\"encryption_enabled\":true,\"path_enc\":\"/server/conf/encode.src\",\"path_dec\":\"/server/conf/decode.bin\"}",
    );

    for method in [
        "rshell_server",
        "sniffer(1)",
        "net_use(\"10.0.0.1\", 22)",
        "scan(null)",
        "scan_address(null, \"0x0\")",
    ] {
        let encode_script = format_script_string(&format!(
            "Encode = function(password)\n  print include_lib(\"/lib/metaxploit.so\").{method}\n  return \"enc_\" + password\nend function"
        ));
        let script = format!(
            "remote = {connect_script}; pc = remote.host_computer; pc.touch(\"/server/conf\", \"encode.src\"); pc.File(\"/server/conf/encode.src\").set_content({encode_script}); pc.File(\"/server/conf/sshd.conf\").set_content({config}); print {connect_script}"
        );

        compare_with_label(
            &client,
            &user,
            &snapshot,
            &format!("ssh-guard:{method}"),
            &[script],
        )
        .await;
    }

    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_scanning_with_an_old_metaxploit() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let install_reply = client
        .install_fixture_library(
            "",
            "libssh.so",
            vec![build_fixture_weakness(Reward::Shell, &[], "guest", "")],
            true,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let (_, content) = collect_player_libraries(&snapshot)
        .into_iter()
        .find(|(path, _)| path == "/lib/libssh.so")
        .unwrap();
    let (address, weakness) =
        resolve_fixture_reply_weakness(&content, &install_reply.weaknesses[0]);
    let scripts = vec![format!(
        "mx = include_lib(\"/lib/metaxploit.so\"); lib = mx.load(\"/lib/libssh.so\"); print mx.scan(lib); print mx.scan_address(lib, \"{address}\"); print mx.scan_address(lib, \"{}\")",
        weakness.unsec_value
    )];

    compare_with_label(&client, &user, &snapshot, "old-metaxploit", &scripts).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_net_use_library_faults() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    for state in ["missing", "invalid", "unexpected", "malformed"] {
        let user = setup_player(&client).await;
        let network = client
            .create_fixture_network(
                "RentServer",
                "flat",
                false,
                vec![
                    greyhack_test_support_client::protocol::test_support::FixtureTarget {
                        name: "ssh".to_owned(),
                        device: "COMPUTER".to_owned(),
                        location: "main".to_owned(),
                        root_password: String::new(),
                        library_state: state.to_owned(),
                        services: vec![
                            greyhack_test_support_client::protocol::test_support::FixtureService {
                                service: "ssh".to_owned(),
                                internal_port: 31_022,
                                public_port: Some(31_022),
                                oldest_library: false,
                            },
                        ],
                    },
                ],
            )
            .await
            .unwrap();
        let account = build_fixture_account(&network, "ssh", "ssh", true);

        join_network(&client, &network.public_ip).await;

        let snapshot = client.network_state().await.unwrap();

        assert!(snapshot.admin.is_none(), "net_use-library:{state}");

        let script = format!(
            "mx = include_lib(\"/lib/metaxploit.so\"); print mx.net_use(\"{}\", {})",
            account.address, account.port
        );

        compare_with_label(
            &client,
            &user,
            &snapshot,
            &format!("net_use-library:{state}"),
            &[script],
        )
        .await;
    }

    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_net_use_topology_faults() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    for fixture in [
        "startup_error",
        "firewall_deny",
        "closed_ports",
        "missing_kernel",
        "symlink_kernel",
        "linked_kernel",
        "linked_foreign_kernel",
        "renamed_kernel",
    ] {
        let user = setup_player(&client).await;
        let network = create_ssh_network_with_kind(&client, "RentServer").await;
        let account = build_fixture_account(&network, "ssh", "ssh", true);
        let main_router_ip = network.main_local_ip.clone();

        join_fixture(&client, &network).await;
        client
            .configure_computer(&main_router_ip, fixture)
            .await
            .unwrap();

        let snapshot = client.network_state().await.unwrap();

        assert!(snapshot.admin.is_none(), "net_use-topology:{fixture}");

        let port = if fixture.ends_with("_kernel") {
            0
        } else {
            account.port
        };
        let target = if port == 0 {
            snapshot.public_ip.clone()
        } else {
            account.address
        };
        let script = format!(
            "mx = include_lib(\"/lib/metaxploit.so\"); print mx.net_use(\"{target}\", {port}); print mx.net_use(\"240.0.0.1\", 22); print mx.net_use(\"10.0.0.1\", 0)"
        );

        compare_with_label(
            &client,
            &user,
            &snapshot,
            &format!("net_use-topology:{fixture}"),
            &[script],
        )
        .await;
    }

    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_local_overflows() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let mut requested_weaknesses = vec![
        build_fixture_weakness(Reward::Shell, &[], "normal_user", ""),
        build_fixture_weakness(Reward::Computer, &[], "", ""),
        build_fixture_weakness(Reward::RandomFolder, &[], "", ""),
        build_fixture_weakness(Reward::ChangePass, &[], "", ""),
        build_fixture_weakness(Reward::RandomFolder, &[], "", "/definitely/missing"),
        build_fixture_weakness(Reward::ChangePass, &[], "guest", ""),
        build_fixture_weakness(Reward::ChangePass, &[], "", ""),
        build_fixture_weakness(Reward::ChangePass, &[], "", ""),
        build_fixture_weakness(Reward::ChangePass, &[], "", ""),
    ];

    requested_weaknesses.extend(
        [
            Requirement::Library,
            Requirement::NumberUsersRegister,
            Requirement::AnyActiveUser,
            Requirement::RootActiveUser,
            Requirement::GuestActiveUser,
            Requirement::PathExist,
        ]
        .into_iter()
        .map(|requirement| build_fixture_weakness(Reward::Shell, &[requirement], "", "")),
    );

    let install_reply = client
        .install_fixture_library("", "metaxploit.so", requested_weaknesses, false)
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let (_, library) = collect_player_libraries(&snapshot)
        .into_iter()
        .find(|(path, _)| path == "/lib/metaxploit.so")
        .unwrap();
    let mut scripts = vec![
        "mx = include_lib(\"/lib/metaxploit.so\"); lib = mx.load(\"/lib/metaxploit.so\"); print lib.overflow(\"0xBAD\", \"missing\"); print lib.overflow(1, \"missing\"); print mx.load(\"/etc/passwd\").overflow(\"0xBAD\", \"missing\")"
            .to_owned(),
    ];

    for (index, fixture) in install_reply.weaknesses.iter().enumerate() {
        let (address, weakness) = resolve_fixture_reply_weakness(&library, fixture);
        let args = match index {
            4 | 6 => "",
            7 => "bad pass",
            8 => "1234567890123456",
            _ => "newpass123",
        };

        scripts.push(build_overflow_script(
            "/lib/metaxploit.so",
            None,
            address,
            weakness,
            args,
        ));
    }

    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let outside_script =
        build_overflow_script("/home/test/outside.so", None, address, weakness, "");
    let linked_script = build_overflow_script("/lib/linked.so", None, address, weakness, "");

    scripts.push(format!(
        "pc = get_shell.host_computer; pc.File(\"/lib/metaxploit.so\").copy(home_dir, \"outside.so\"); {outside_script}"
    ));
    scripts.push(format!(
        "pc = get_shell.host_computer; pc.File(\"/lib/metaxploit.so\").copy(home_dir, \"linked.so\"); pc.File(home_dir + \"/linked.so\").symlink(\"/lib\", \"linked.so\"); {linked_script}"
    ));

    assert_eq!(
        scripts.len(),
        18,
        "the fixture covers rewards, requirements, and library paths"
    );

    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_snapshot_outcomes(&scripts, &user, &snapshot);

    let actual_outcomes = collect_game_outcomes(&client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes);
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_firewall_reward_on_a_computer() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let requested_weaknesses = vec![build_fixture_weakness(Reward::FirewallDisable, &[], "", "")];
    let install_reply = client
        .install_fixture_library("", "kernel_router.so", requested_weaknesses, false)
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let (_, library) = collect_player_libraries(&snapshot)
        .into_iter()
        .find(|(path, _)| path == "/lib/kernel_router.so")
        .unwrap();
    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let script = build_overflow_script("/lib/kernel_router.so", None, address, weakness, "");

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_remote_overflows() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network(&client).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let ssh_ip = account.address;
    let ssh_port = account.port;

    join_fixture(&client, &network).await;

    let mut requested_weaknesses = vec![
        build_fixture_weakness(Reward::Shell, &[], "guest", ""),
        build_fixture_weakness(Reward::Computer, &[], "guest", ""),
        build_fixture_weakness(Reward::RandomFolder, &[], "guest", ""),
    ];

    requested_weaknesses.extend(
        [
            Requirement::Library,
            Requirement::NumberUsersRegister,
            Requirement::AnyActiveUser,
            Requirement::RootActiveUser,
            Requirement::PortForward,
            Requirement::GuestActiveUser,
            Requirement::PathExist,
        ]
        .into_iter()
        .map(|requirement| build_fixture_weakness(Reward::Shell, &[requirement], "guest", "")),
    );

    let install_reply = client
        .install_fixture_library(&ssh_ip, "libssh.so", requested_weaknesses, false)
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let library = find_computer_library(&snapshot, &ssh_ip, "libssh.so");
    let scripts: Vec<String> = install_reply
        .weaknesses
        .iter()
        .map(|fixture| {
            let (address, weakness) = resolve_fixture_reply_weakness(&library, fixture);

            build_overflow_script("", Some((&ssh_ip, ssh_port)), address, weakness, "")
        })
        .collect();

    assert!(install_reply.weaknesses.iter().any(|weakness| {
        weakness
            .requirements
            .contains(&u8::try_from(Requirement::PortForward.code()).unwrap())
    }));
    assert!(!scripts.is_empty());

    compare_in_any_user(&client, &user, &snapshot, &scripts).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_remote_router_firewall() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_router_ssh_network(&client, false).await;
    let initial_snapshot = join_fixture(&client, &network).await;
    let main_router_ip = initial_snapshot.nodes[0].local_ip.clone();

    client
        .configure_computer(&main_router_ip, "firewall_deny")
        .await
        .unwrap();

    let requested_weaknesses = vec![build_fixture_weakness(Reward::Shell, &[], "guest", "")];
    let install_reply = client
        .install_fixture_library(
            &main_router_ip,
            "kernel_router.so",
            requested_weaknesses,
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();
    let library = find_router_library(&snapshot, &main_router_ip);
    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let script = build_overflow_script("", Some((&main_router_ip, 0)), address, weakness, "");

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_overflows_without_normal_users() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_ssh_network_with_kind(&client, "RentServer").await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);

    join_fixture(&client, &network).await;
    client
        .configure_computer(&account.address, "root_only")
        .await
        .unwrap();

    let requested_weaknesses = vec![build_fixture_weakness(
        Reward::Shell,
        &[],
        "normal_user",
        "",
    )];
    let install_reply = client
        .install_fixture_library(&account.address, "libssh.so", requested_weaknesses, false)
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();

    assert!(snapshot.admin.is_none(), "root-only-shell");

    let library = find_computer_library(&snapshot, &account.address, "libssh.so");
    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let script = build_overflow_script(
        "",
        Some((&account.address, account.port)),
        address,
        weakness,
        "",
    );

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;

    let network = create_router_ssh_network_with_kind(&client, "RentServer", false).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let initial_snapshot = join_fixture(&client, &network).await;
    let main_router_ip = initial_snapshot.nodes[0].local_ip.clone();

    client
        .configure_computer(&account.address, "root_only")
        .await
        .unwrap();

    let requested_weaknesses = vec![build_fixture_weakness(
        Reward::Computer,
        &[],
        "normal_user",
        "",
    )];
    let install_reply = client
        .install_fixture_library(
            &main_router_ip,
            "kernel_router.so",
            requested_weaknesses,
            false,
        )
        .await
        .unwrap();
    let snapshot = client.network_state().await.unwrap();

    assert!(snapshot.admin.is_none(), "root-only-router-computer");

    let library = find_router_library(&snapshot, &main_router_ip);
    let (address, weakness) =
        resolve_fixture_reply_weakness(&library, &install_reply.weaknesses[0]);
    let script = build_overflow_script(
        "",
        Some((&main_router_ip, 0)),
        address,
        weakness,
        &account.address,
    );

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_router_overflows() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_router_ssh_network(&client, true).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let ssh_ip = account.address;
    let initial_snapshot = join_fixture(&client, &network).await;
    let routers: Vec<String> = initial_snapshot
        .nodes
        .iter()
        .filter(|node| matches!(node.node, LanNodeKind::Router(_)))
        .map(|node| node.local_ip.clone())
        .collect();
    let requested_weaknesses = vec![
        build_fixture_weakness(Reward::Shell, &[], "guest", ""),
        build_fixture_weakness(Reward::Computer, &[], "guest", ""),
        build_fixture_weakness(Reward::FirewallDisable, &[], "guest", ""),
        build_fixture_weakness(Reward::RandomFolder, &[Requirement::LocalNetwork], "", ""),
        build_fixture_weakness(Reward::RandomFolder, &[Requirement::ConnGateway], "", ""),
    ];
    let install_reply = client
        .install_fixture_library(&routers[0], "kernel_router.so", requested_weaknesses, false)
        .await
        .unwrap();

    // Use the same content at this version on every router so each net session dumps the requested zones.
    for router in routers.iter().skip(1) {
        client
            .write_router_kernel(router, &install_reply.content)
            .await
            .unwrap();
    }

    let snapshot = client.network_state().await.unwrap();
    let mut scripts = Vec::new();
    let mut firewall_scripts = Vec::new();
    let mut has_firewall_script = false;

    for ip in &routers {
        let library = find_router_library(&snapshot, ip);

        for fixture in &install_reply.weaknesses {
            let (address, weakness) = resolve_fixture_reply_weakness(&library, fixture);
            let script = build_overflow_script(
                "",
                Some((ip, 0)),
                address,
                weakness,
                if weakness.reward == Reward::FirewallDisable {
                    ""
                } else {
                    &ssh_ip
                },
            );

            if weakness.reward == Reward::FirewallDisable {
                if !has_firewall_script {
                    has_firewall_script = true;
                    firewall_scripts.push(format!(
                        "{script}; print get_router(\"{ip}\").firewall_rules"
                    ));
                }
            } else {
                scripts.push(script);
            }
        }
    }

    let computer_library = find_router_library(&snapshot, &routers[0]);
    let (computer_address, computer_weakness) =
        resolve_fixture_reply_weakness(&computer_library, &install_reply.weaknesses[1]);

    for argument in ["", "bad", "10.0.0.1"] {
        scripts.push(build_overflow_script(
            "",
            Some((&routers[0], 0)),
            computer_address,
            computer_weakness,
            argument,
        ));
    }

    scripts.extend(firewall_scripts);
    assert!(routers.len() >= 3);
    assert!(has_firewall_script, "the fixture covers firewall disabling");
    assert!(scripts.len() >= 2, "the fixture covers router rewards");

    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = without_users(collect_snapshot_outcomes(&scripts, &user, &snapshot));

    let actual_outcomes = without_users(collect_game_outcomes(&client, &scripts).await);

    assert_eq!(actual_outcomes, expected_outcomes);
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_router_requirements() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;

    let network = create_router_ssh_network(&client, false).await;
    let account = build_fixture_account(&network, "ssh", "ssh", false);
    let ssh_ip = account.address;
    let initial_snapshot = join_fixture(&client, &network).await;
    let main_router_ip = initial_snapshot.nodes[0].local_ip.clone();
    let lan_router_ip = collect_router_libraries(&initial_snapshot)
        .into_iter()
        .map(|(ip, _)| ip)
        .find(|ip| ip != &main_router_ip)
        .expect("a LAN router with a kernel library");

    // The main router is in the player's subnet, the LAN router isn't.
    for (router, requirement) in [
        (main_router_ip.as_str(), Requirement::ConnGateway),
        (main_router_ip.as_str(), Requirement::LocalNetwork),
        (lan_router_ip.as_str(), Requirement::LocalNetwork),
    ] {
        let original_reply = client
            .set_router_kernel_requirement(router, u8::try_from(requirement.code()).unwrap())
            .await
            .unwrap();
        let snapshot = client.network_state().await.unwrap();
        let kernel = find_router_library(&snapshot, router);
        let (address, weakness) = find_weakness(&kernel, |weakness| {
            weakness.requirements.contains(&requirement)
        })
        .unwrap_or_else(|| panic!("missing {requirement:?} in {kernel:?}"));
        let script = build_overflow_script("", Some((router, 0)), address, weakness, &ssh_ip);
        // A computer reward of a `normal_user` weakness names a user the game draws at random.
        let expected_outcomes =
            without_users(collect_snapshot_outcomes(&[&script], &user, &snapshot));

        let actual_outcomes = without_users(collect_game_outcomes(&client, &[&script]).await);

        client
            .write_router_kernel(router, &original_reply.original)
            .await
            .unwrap();
        assert_eq!(actual_outcomes, expected_outcomes, "{requirement:?}");
    }

    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_reverse_shells() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = client.spawn_network("RentServer").await.unwrap();

    join_network(&client, &network.public_ip).await;
    client
        .install_library(
            "",
            "librshell.so",
            u8::try_from(Reward::Shell.code()).unwrap(),
        )
        .await
        .unwrap();

    let before_snapshot = client.network_state().await.unwrap();

    client
        .allow_firewall(&before_snapshot.nodes[0].local_ip)
        .await
        .unwrap();

    let before_snapshot = client.network_state().await.unwrap();
    let public_ip = before_snapshot.public_ip.clone();
    let failures = format!(
        r#"mx = include_lib("/lib/metaxploit.so")
print mx.rshell_client("bad", 1222, "client")
print mx.rshell_client("240.0.0.1", 1222, "client")
print mx.rshell_client("{public_ip}", 9999, "client")
print mx.rshell_client("{public_ip}", 1222, "bad name")
print mx.rshell_client("{public_ip}", 1222, "1234567890123456789012345")
print mx.rshell_client("{public_ip}", 1222, "kernel_task")
print mx.rshell_remove
print mx.rshell_remove(1)
print mx.rshell_server"#
    );

    compare_in_snapshot(&client, &user, &before_snapshot, &[failures]).await;

    let install_script = format!(
        "root = get_shell(\"root\", \"test\"); pc = root.host_computer; pc.touch(\"/root\", \"rshell-install.src\"); pc.File(\"/root/rshell-install.src\").set_content({}); print root.build(\"/root/rshell-install.src\", \"/root\"); print root.launch(\"/root/rshell-install\")",
        format_script_string(
            "rshell = include_lib(\"/lib/librshell.so\"); print rshell.install_service"
        )
    );

    compare_in_snapshot(&client, &user, &before_snapshot, &[install_script]).await;

    let installed_snapshot = client.network_state().await.unwrap();
    let no_forward = r#"mx = include_lib("/lib/metaxploit.so")
print mx.rshell_server
print mx.rshell_remove
print mx.rshell_remove(1)"#
        .to_owned();

    compare_in_snapshot(&client, &user, &installed_snapshot, &[no_forward]).await;

    let local_ip = installed_snapshot
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Computer(computer) if computer.player => Some(node.local_ip.clone()),
            _ => None,
        })
        .expect("the player's LAN address");

    client.forward_rshell(&local_ip).await.unwrap();

    let snapshot = client.network_state().await.unwrap();
    let child = format!(
        "mx = include_lib(\"/lib/metaxploit.so\"); wait(0.2); print mx.rshell_client(\"{public_ip}\", 1222, \"client\"); wait(1)"
    );
    let script = format!(
        r#"root = get_shell("root", "test")
pc = root.host_computer
pc.touch("/root", "rshell-client.src")
pc.File("/root/rshell-client.src").set_content({})
root.build("/root/rshell-client.src", "/root")
root.launch("/root/rshell-client")
mx = include_lib("/lib/metaxploit.so")
print "server ready"
shells = []
for i in range(0, 499)
  shells = mx.rshell_server
  if shells.len > 0 then break
  wait(0.02)
end for
print shells.len
if shells.len > 0 then print typeof(shells[0])"#,
        format_script_string(&child)
    );

    let outcomes = compare_in_real_time(&client, &user, &snapshot, &[script]).await;

    assert_success(&outcomes);
    assert!(
        outcomes[0]
            .output
            .as_deref()
            .is_some_and(|output| output.trim_end().ends_with("shell")),
        "the client did not connect: {outcomes:?}"
    );
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_reverse_shell_from_another_program() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = create_rshell_server_network(&client, "RentServer").await;
    let server = r#"mx = include_lib("/lib/metaxploit.so")
print "before " + mx.rshell_server.len
wait(2)
print "after " + mx.rshell_server.len"#;
    let connecting_script = format!(
        r#"wait(0.5)
mx = include_lib("/lib/metaxploit.so")
print mx.rshell_client("{}", 1222, "client")
wait(4)"#,
        snapshot.public_ip
    );

    compare_pair_in_snapshot(&client, &user, &snapshot, [server, &connecting_script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_reverse_shell_limits_removal_and_pruning() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let snapshot = create_rshell_server_network(&client, "RentServer").await;
    let script = format!(
        r#"mx = include_lib("/lib/metaxploit.so")
print mx.rshell_remove
results = []
for i in range(1, 17)
  results.push(mx.rshell_client("{}", 1222, "client"))
end for
print results
shells = []
for i in range(0, 49)
  shells = mx.rshell_server
  if shells.len == 16 then break
  wait(0.02)
end for
print shells.len
print mx.rshell_remove(1)
print mx.rshell_remove([get_shell])
print mx.rshell_remove([shells[0], 1])
print mx.rshell_remove([shells[0]])
print mx.rshell_remove([shells[0]])
print mx.rshell_server.len
print mx.rshell_remove(null)
print mx.rshell_remove([])
print mx.rshell_server.len
print mx.rshell_client("{}", 1222, "stale")
stale_shells = []
for i in range(0, 49)
  stale_shells = mx.rshell_server
  if stale_shells.len == 1 then break
  wait(0.02)
end for
print stale_shells.len
pc = get_shell.host_computer
for line in pc.show_procs.split(char(10))[1:]
  parts = line.split(" ")
  if parts[-1] == "stale" then print pc.close_program(parts[1].to_int)
end for
print mx.rshell_server.len
print mx.rshell_remove"#,
        snapshot.public_ip, snapshot.public_ip
    );

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_reverse_shell_removal_on_a_ctf_network() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = client.spawn_ctf_network().await.unwrap();
    let snapshot = create_rshell_server_network_at(&client, &network.public_ip).await;
    let script = format!(
        "mx = include_lib(\"/lib/metaxploit.so\"); print mx.rshell_server; print mx.rshell_remove(1); print mx.rshell_client(\"{}\", 1222, \"client\")",
        network.public_ip
    );

    compare_with_label(&client, &user, &snapshot, "rshell-ctf", &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_reverse_shell_removal_during_ssh_encryption() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let network = create_dual_service_network(&client).await;
    let account = build_fixture_account(&network, "dual", "ssh", true);
    let address = network.public_ip.clone();
    let port = account.port;
    let password = account.root_password;
    let snapshot = join_fixture(&client, &network).await;
    let connect_script =
        format!("get_shell.connect_service(\"{address}\", {port}, \"root\", \"{password}\")");
    let encode_script = format_script_string(
        "Encode = function(password)\n  print include_lib(\"/lib/metaxploit.so\").rshell_remove\n  return \"enc_\" + password\nend function",
    );
    let config = format_script_string(
        "{\"encryption_enabled\":true,\"path_enc\":\"/server/conf/encode.src\",\"path_dec\":\"/server/conf/decode.bin\"}",
    );
    let script = format!(
        "remote = {connect_script}; pc = remote.host_computer; pc.touch(\"/server/conf\", \"encode.src\"); pc.File(\"/server/conf/encode.src\").set_content({encode_script}); pc.File(\"/server/conf/sshd.conf\").set_content({config}); print {connect_script}"
    );

    compare_in_snapshot(&client, &user, &snapshot, &[script]).await;
    client.shutdown();
}

#[tokio::test]
async fn should_match_intrinsics_for_a_concurrent_sniffer() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;

    for fixture in ["save", "home_readonly"] {
        let user = setup_player(&client).await;
        let network = create_ssh_network_with_kind(&client, "RentServer").await;
        let account = build_fixture_account(&network, "ssh", "ssh", false);

        join_fixture(&client, &network).await;

        let connect_script = format!(
            "get_shell.connect_service(\"{}\", {}, \"root\", \"{}\")",
            account.address, account.port, account.root_password
        );
        let encode_script = format_script_string(
            "Encode = function(password)\n  return \"enc_\" + password\nend function",
        );
        let config = format_script_string(
            "{\"encryption_enabled\":true,\"path_enc\":\"/server/conf/encode.src\",\"path_dec\":\"/server/conf/decode.bin\"}",
        );
        let setup = format!(
            "remote = {connect_script}; pc = remote.host_computer; pc.touch(\"/server/conf\", \"encode.src\"); pc.File(\"/server/conf/encode.src\").set_content({encode_script}); pc.File(\"/server/conf/sshd.conf\").set_content({config}); print {connect_script}"
        );

        assert_success(&collect_game_outcomes(&client, &[&setup]).await);

        if fixture == "home_readonly" {
            client
                .configure_computer("", "home_readonly")
                .await
                .unwrap();
        }

        let snapshot = client.network_state().await.unwrap();
        let sniffing_script = r#"mx = include_lib("/lib/metaxploit.so")
print mx.sniffer(0)
f = get_shell.host_computer.File(home_dir + "/encode.src")
print f == null
if f != null then print f.get_content"#;
        let login_script = format!(
            "wait(0.2); print typeof(get_shell.connect_service(\"{}\", {}, \"root\", \"{}\"))",
            account.address, account.port, account.root_password
        );

        compare_pair_with_label(
            &client,
            &user,
            &snapshot,
            &format!("sniffer-encoder:{fixture}"),
            [sniffing_script, &login_script],
        )
        .await;
    }

    client.shutdown();
}
