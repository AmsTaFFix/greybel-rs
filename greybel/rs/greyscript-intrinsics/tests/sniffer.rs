use duplex_channel::ChannelOptions;
use duplex_client::Client;
use greybel_test_support::future::block_on;
use greybel_test_support::greyhack;
use greybel_test_support::interpreter::{create_constant_clock, create_snapshot_options};
use greybel_test_support::local::run_local;
use greybel_test_support::world::{change_computer, drain_work_completions};
use greyhack_behaviour::{DeviceKind, ServiceId};
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_assets::ssh_encode;
use greyhack_world_core::Database;
use greyhack_world_intrusion::SnifferPacket;
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::protocol::{
    IncludedLibrary, MetaxploitSniffer, PlayerIncludeLib, Program, StartProgram,
};

use crate::support::network::{SERVICE_SEED, format_literal};
use crate::support::scripts::run_both_on_host;
use crate::support::sniffer::find_remote_service;
use crate::support::{create_world_options, read_routers};

#[test]
fn should_capture_a_connection_through_the_sniffers_network() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let player = world.handle.player();
    let player_ip = format!(
        "{}/{}",
        block_on(world.modules.core.networks.topology.read_public_ip(player)).unwrap(),
        block_on(world.modules.core.networks.topology.find_computer(player))
            .unwrap()
            .unwrap()
            .local_ip
    );
    let sniffer = block_on(world.modules.intrusion.sniffers.start_sniffer(player))
        .unwrap()
        .unwrap();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();

    let ends = drain_work_completions(&world);

    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].id, sniffer);

    let packet = ends
        .into_iter()
        .next()
        .unwrap()
        .take::<SnifferPacket>()
        .expect("a sniffer packet");

    assert_eq!(packet.source, player_ip);
    assert_eq!(packet.destination, target.address);
    assert_eq!(packet.protocol, target.port.to_string());
}

#[test]
fn should_capture_a_failed_login() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let player = world.handle.player();
    let sniffer = block_on(world.modules.intrusion.sniffers.start_sniffer(player))
        .unwrap()
        .unwrap();

    let result = block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        "incorrect",
        &[],
    ))
    .unwrap();

    assert!(result.is_err());

    let ends = drain_work_completions(&world);

    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].id, sniffer);
    assert!(
        ends.into_iter()
            .next()
            .unwrap()
            .take::<SnifferPacket>()
            .is_ok()
    );
}

#[test]
fn should_capture_only_the_devices_on_a_packets_path() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let target_computer = target.computer;
    let unrelated_device = *target
        .devices
        .iter()
        .find(|device| **device != target_computer)
        .expect("an unrelated device on the target LAN");
    let unrelated_sniffer = block_on(
        world
            .modules
            .intrusion
            .sniffers
            .start_sniffer(unrelated_device),
    )
    .unwrap()
    .unwrap();

    let player = world.handle.player();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();
    assert!(drain_work_completions(&world).is_empty());

    let target_sniffer = block_on(
        world
            .modules
            .intrusion
            .sniffers
            .start_sniffer(target_computer),
    )
    .unwrap()
    .unwrap();

    let player = world.handle.player();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();

    let ends = drain_work_completions(&world);

    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].id, target_sniffer);
    assert_ne!(ends[0].id, unrelated_sniffer);
}

#[test]
fn should_capture_on_the_destination_router() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let sniffer = block_on(
        world
            .modules
            .intrusion
            .sniffers
            .start_sniffer(target.router.computer()),
    )
    .unwrap()
    .unwrap();

    let player = world.handle.player();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();

    let ends = drain_work_completions(&world);

    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].id, sniffer);
    assert!(
        ends.into_iter()
            .next()
            .unwrap()
            .take::<SnifferPacket>()
            .is_ok()
    );
}

#[test]
fn should_capture_on_hub_siblings() {
    let mut world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let holder = block_on(
        world
            .modules
            .core
            .networks
            .topology
            .find_computer(target.computer),
    )
    .unwrap()
    .unwrap()
    .parent
    .expect("the destination's device");
    let peer = block_on(world.modules.creation.network_generation.add_computer_to(
        greyhack_world_core::RouterId::from_computer(holder),
        &greyhack_world_creation::ComputerOptions::default(),
    ))
    .unwrap()
    .expect("a sibling on the destination's device");

    block_on(change_computer(&mut world, holder, |row| {
        row.kind = DeviceKind::Hub;
    }));

    let sniffer = block_on(world.modules.intrusion.sniffers.start_sniffer(peer))
        .unwrap()
        .unwrap();

    let player = world.handle.player();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();

    let ends = drain_work_completions(&world);

    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].id, sniffer);
    assert!(
        ends.into_iter()
            .next()
            .unwrap()
            .take::<SnifferPacket>()
            .is_ok()
    );
}

#[test]
fn should_keep_lan_endpoints_in_a_captured_login() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let target_computer = target.computer;
    let target_ip = block_on(
        world
            .modules
            .core
            .networks
            .topology
            .find_computer(target_computer),
    )
    .unwrap()
    .unwrap()
    .local_ip;
    let source = *target
        .devices
        .iter()
        .find(|device| **device != target_computer)
        .expect("a source on the same LAN");
    let source_ip = format!(
        "{}/{}",
        block_on(world.modules.core.networks.topology.read_public_ip(source)).unwrap(),
        block_on(world.modules.core.networks.topology.find_computer(source))
            .unwrap()
            .unwrap()
            .local_ip
    );
    let sniffer = block_on(world.modules.intrusion.sniffers.start_sniffer(source))
        .unwrap()
        .unwrap();

    block_on(world.modules.core.networks.connect.connect_service(
        source,
        &target_ip,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();

    let ends = drain_work_completions(&world);

    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].id, sniffer);

    let packet = ends
        .into_iter()
        .next()
        .unwrap()
        .take::<SnifferPacket>()
        .expect("a sniffer packet");

    assert_eq!(packet.source, source_ip);
    assert_eq!(packet.destination, target_ip);
    assert_eq!(packet.protocol, target.port.to_string());
}

#[test]
fn should_not_capture_a_connection_of_other_networks() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 2)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let player = world.handle.player();
    let other_devices = read_routers(&world)
        .into_iter()
        .filter(|router| router.id != target.router)
        .map(|router| {
            block_on(world.modules.core.networks.topology.list_devices(router.id)).unwrap()
        })
        .find(|devices| !devices.contains(&player))
        .expect("a third network");

    block_on(
        world
            .modules
            .intrusion
            .sniffers
            .start_sniffer(other_devices[0]),
    )
    .unwrap()
    .unwrap();

    block_on(world.modules.core.networks.connect.connect_service(
        player,
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
        &[],
    ))
    .unwrap()
    .unwrap();

    assert!(drain_work_completions(&world).is_empty());
}

#[test]
fn should_capture_the_clients_encoded_ssh_password_after_decode() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let target_computer = target.computer;

    block_on(world.modules.services.installer.install_service(
        target_computer,
        ServiceId::Ssh,
        "1.0.0",
    ))
    .unwrap();

    let address = target.address;
    let password = target.password;
    let files = [
        (
            "/server/conf/sshd.conf",
            r#"{"encryption_enabled":true,"path_enc":"/server/encode.src","path_dec":"/server/decode.bin"}"#,
        ),
        (
            "/server/encode.src",
            "print(\">END;enc_\" + params[1] + \";1\")",
        ),
        (
            "/server/decode.bin",
            "print(\">END;\" + params[1][4:] + \";1\")",
        ),
    ];

    for (path, content) in files {
        let mut file = block_on(world.modules.core.files.lookup.find_file(
            target_computer,
            path,
            false,
        ))
        .unwrap()
        .unwrap();

        file.data_mut().unwrap().content = content.to_owned();
        block_on(world.modules.core.files.changes.save_node(&file)).unwrap();
    }

    let connection_script = format!(
        "shell = get_shell.connect_service({}, {}, {}, {})\nprint shell != null",
        format_literal(&address),
        target.port,
        format_literal(&target.user),
        format_literal(&password)
    );

    let (capture_result, connection_output, error) = run_local(async {
        let server = WorldServer::with_database(
            world,
            Database::open_in_memory().await.unwrap(),
            create_constant_clock(),
        )
        .await
        .unwrap();
        let transport = server.connect_on_tokio();
        let sniffer = Client::<Program, _>::new(&transport, ChannelOptions::default())
            .connect()
            .unwrap();
        let user = PlayerOptions::default().user;
        let session = sniffer
            .send(&StartProgram {
                user: user.clone().into(),
                path: Some("/bin/sniffer".into()),
                safe_terminal: false,
            })
            .unwrap()
            .await
            .unwrap();
        let library = sniffer
            .send(&PlayerIncludeLib {
                program: session.program,
                path: "/lib/metaxploit.so".into(),
            })
            .unwrap()
            .await
            .unwrap();
        let IncludedLibrary::Metaxploit(metaxploit) = library else {
            panic!("the player has metaxploit.so");
        };
        let request = sniffer
            .send(&MetaxploitSniffer {
                program: session.program,
                metaxploit,
                encode_source: false,
                program_path: "/bin/sniffer".into(),
            })
            .unwrap();
        let (lines, options) = create_snapshot_options();
        let (capture_result, error) = futures_util::future::join(
            request,
            greyhack::run_in_server(&server, &connection_script, &user, true, options),
        )
        .await;

        (capture_result.unwrap(), lines.text(), error)
    });

    assert_eq!(error, None);
    assert!(connection_output.ends_with("\n1"), "{connection_output}");

    let captured_packet = capture_result.unwrap();

    assert!(captured_packet.encrypted);
    assert_eq!(
        captured_packet.password,
        format!("enc_{password}"),
        "{captured_packet:?}"
    );
}

#[test]
fn should_wait_for_a_packet_and_save_its_encoder_when_requested() {
    let world = block_on(World::generate(&create_world_options(SERVICE_SEED, 1)))
        .expect("a generated world");
    let target = find_remote_service(&world);
    let target_computer = target.computer;

    block_on(world.modules.services.installer.install_service(
        target_computer,
        ServiceId::Ssh,
        "1.0.0",
    ))
    .unwrap();

    let sniffer_script = "meta = include_lib(\"/lib/metaxploit.so\")\ncaptured = meta.sniffer(1)\nget_shell.host_computer.touch(\"/home/test\", \"captured\")\nprint captured.indexOf(\"Incoming data captured\") != null";
    let connection_script = format!(
        "while not get_shell.host_computer.File(\"/home/test/captured\")\n  get_shell.connect_service({}, {}, {}, {}, {})\nend while\nprint \"done\"",
        format_literal(&target.address),
        target.port,
        format_literal(&target.user),
        format_literal(&target.password),
        format_literal(&target.service)
    );

    let (sniffer_output, connection_output, world) =
        run_both_on_host(sniffer_script, &connection_script, world);

    assert_eq!(sniffer_output, "1");
    assert_eq!(connection_output, "done");
    assert_eq!(
        block_on(world.modules.core.files.lookup.read_content(
            world.handle.player(),
            "/home/test/encode.src",
            false
        ))
        .unwrap()
        .as_deref(),
        Some(ssh_encode())
    );
}
