use greybel_test_support::future::block_on;
use greyhack_world::World;

use crate::support::create_world_options;
use crate::support::network::{SERVICE_SEED, list_remote_services};
use crate::support::scripts::run_on_host;
use crate::support::system_log::{
    ADDRESS, DELETED_FILE, UNSEC_VALUE, create_world_with_service,
    create_world_with_shell_weakness, find_router_computer, format_connect_script,
    format_delete_script, read_entries, read_public_ip, run_typing,
};

#[test]
fn should_log_a_connection_on_the_target_the_player_and_the_router() {
    let (world, target) = create_world_with_service();
    let player = world.handle.player();
    let player_ip = read_public_ip(&world, player);
    let router = find_router_computer(&world, player);
    let local_ip = block_on(world.modules.core.networks.topology.find_computer(player))
        .unwrap()
        .unwrap()
        .local_ip;
    let target_ip = read_public_ip(&world, target.computer);
    let script = format_connect_script(
        &target.address,
        target.port,
        &target.service,
        &target.user,
        &target.password,
    );

    let (output, error, world) = run_on_host(&script, world, true);

    assert_eq!((output.trim_end(), error.as_deref()), ("shell", None));
    assert_eq!(
        read_entries(&world, target.computer),
        [
            (
                0,
                player_ip.clone(),
                i64::from(target.port),
                String::new(),
                String::new()
            ),
            (
                2,
                player_ip.clone(),
                i64::from(target.port),
                String::new(),
                String::new()
            ),
        ]
    );
    assert_eq!(
        read_entries(&world, player),
        [(4, player_ip.clone(), 0, String::new(), target_ip.clone())]
    );
    assert_eq!(
        read_entries(&world, router),
        [(4, local_ip, 0, String::new(), target_ip)]
    );
}

#[test]
fn should_log_nothing_for_a_wrong_password() {
    let (world, target) = create_world_with_service();
    let player = world.handle.player();
    let script = format_connect_script(
        &target.address,
        target.port,
        &target.service,
        &target.user,
        "wrong",
    );

    let (_, error, world) = run_on_host(&script, world, true);

    assert_eq!(error, None);
    assert_eq!(read_entries(&world, target.computer), []);
    assert_eq!(read_entries(&world, player), []);
}

#[test]
fn should_log_a_deleted_file_with_its_path() {
    let world = block_on(World::new(&greyhack_world::PlayerOptions::default())).expect("a world");
    let player = world.handle.player();
    let player_ip = read_public_ip(&world, player);
    let script = "pc = get_shell.host_computer\npc.touch(home_dir, \"missing.txt\")\nprint pc.File(home_dir + \"/missing.txt\").delete\nprint pc.File(home_dir + \"/missing.txt\") == null";

    let (output, error, world) = run_on_host(script, world, true);

    assert_eq!(error, None);
    assert_eq!(output.trim_end(), "\n1");

    let user = greyhack_world::PlayerOptions::default().user;

    assert_eq!(
        read_entries(&world, player),
        [(
            3,
            player_ip,
            0,
            format!("/home/{user}/missing.txt"),
            String::new()
        )]
    );
}

#[test]
fn should_log_a_file_deleted_through_a_remote_shell() {
    let (world, target) = create_world_with_service();
    let player = world.handle.player();
    let player_ip = read_public_ip(&world, player);
    let script = format!(
        "shell = get_shell.connect_service(\"{}\", {}, \"{}\", \"{}\", \"{}\")\npc = shell.host_computer\npc.touch(\"/home/guest\", \"missing.txt\")\nprint pc.File(\"/home/guest/missing.txt\").delete",
        target.address, target.port, target.user, target.password, target.service
    );

    let (_, error, world) = run_on_host(&script, world, true);

    assert_eq!(error, None);
    assert_eq!(
        read_entries(&world, target.computer).last(),
        Some(&(
            3,
            player_ip,
            0,
            "/home/guest/missing.txt".to_owned(),
            String::new()
        ))
    );
}

#[test]
fn should_log_the_first_address_after_a_connection_to_the_same_computer() {
    let (world, target) = create_world_with_service();
    let player_ip = read_public_ip(&world, world.handle.player());
    let script = format_delete_script(&target, "shell.host_computer.local_ip", &target);

    let (_, error, world) = run_on_host(&script, world, true);

    assert_eq!(error, None);
    assert_eq!(
        read_entries(&world, target.computer).last(),
        Some(&(3, player_ip, 0, DELETED_FILE.to_owned(), String::new()))
    );
}

#[test]
fn should_log_the_public_address_of_another_computer_in_the_same_network() {
    let world =
        block_on(World::generate(&create_world_options(SERVICE_SEED, 16))).expect("a world");
    let services: Vec<_> = list_remote_services(&world)
        .into_iter()
        .filter(|service| service.service == "ssh")
        .collect();
    let (source, target) = services
        .iter()
        .flat_map(|source| services.iter().map(move |target| (source, target)))
        .find(|(source, target)| {
            source.router == target.router && source.computer != target.computer
        })
        .expect("two computers with services in one network");
    let public_ip = read_public_ip(&world, source.computer);
    let script = format_delete_script(source, &format!("\"{}\"", target.address), target);

    let (_, error, world) = run_on_host(&script, world, true);

    assert_eq!(error, None);
    assert_eq!(
        read_entries(&world, target.computer).last(),
        Some(&(3, public_ip, 0, DELETED_FILE.to_owned(), String::new()))
    );
}

#[test]
fn should_log_a_net_session_on_a_service() {
    let (world, target) = create_world_with_service();
    let player = world.handle.player();
    let player_ip = read_public_ip(&world, player);
    let script = format!(
        "mx = include_lib(\"/lib/metaxploit.so\")\nsession = mx.net_use(\"{}\", {})\nprint typeof(session)\nrouter = mx.net_use(\"{}\", 0)\nprint typeof(router)",
        target.address, target.port, target.address
    );

    let (output, error, world) = run_on_host(&script, world, true);

    assert_eq!(error, None);
    assert!(output.starts_with("NetSession"), "{output}");
    assert_eq!(
        read_entries(&world, target.computer),
        [(
            0,
            player_ip,
            i64::from(target.port),
            String::new(),
            String::new()
        )]
    );
    assert_eq!(
        read_entries(&world, find_router_computer(&world, target.computer)),
        []
    );
}

#[test]
fn should_log_a_shell_from_an_overflow() {
    let (world, target) = create_world_with_shell_weakness();
    let player = world.handle.player();
    let player_ip = read_public_ip(&world, player);
    let router = find_router_computer(&world, player);
    let local_ip = block_on(world.modules.core.networks.topology.find_computer(player))
        .unwrap()
        .unwrap()
        .local_ip;
    let target_ip = read_public_ip(&world, target.computer);
    let script = format!(
        "mx = include_lib(\"/lib/metaxploit.so\")\nsession = mx.net_use(\"{}\", {})\nlib = session.dump_lib\nshell = lib.overflow(\"{ADDRESS}\", \"{UNSEC_VALUE}\")\nprint typeof(shell)",
        target.address, target.port
    );

    let (output, error, world) = run_on_host(&script, world, true);

    assert_eq!(error, None);
    assert!(output.trim_end().ends_with("shell"), "{output}");
    assert_eq!(
        read_entries(&world, target.computer),
        [
            (
                0,
                player_ip.clone(),
                i64::from(target.port),
                String::new(),
                String::new()
            ),
            (
                2,
                player_ip.clone(),
                i64::from(target.port),
                String::new(),
                String::new()
            ),
        ]
    );
    assert_eq!(
        read_entries(&world, player),
        [(4, player_ip.clone(), 0, String::new(), target_ip.clone())]
    );
    assert_eq!(
        read_entries(&world, router),
        [(4, local_ip, 0, String::new(), target_ip)]
    );
}

#[test]
fn should_log_a_terminal_left_with_exit() {
    let (world, target) = create_world_with_service();
    let player = world.handle.player();
    let player_ip = read_public_ip(&world, player);
    let script = format!(
        "shell = get_shell.connect_service(\"{}\", {}, \"{}\", \"{}\", \"{}\")\nprint shell.start_terminal\nprint \"back\"",
        target.address, target.port, target.user, target.password, target.service
    );

    let (output, error, world) = run_typing(&script, world, &["exit"]);

    assert_eq!(error, None);
    assert!(output.trim_end().ends_with("back"), "{output}");

    let on_target = read_entries(&world, target.computer);

    assert_eq!(
        on_target.last(),
        Some(&(1, player_ip, 0, String::new(), String::new()))
    );
    assert_eq!(on_target.len(), 3, "{on_target:?}");
}

#[test]
fn should_log_the_first_address_after_leaving_a_terminal_within_a_terminal_of_the_same_computer() {
    let (world, target) = create_world_with_service();
    let player_ip = read_public_ip(&world, world.handle.player());
    let login = format!(
        "{port}, \"{user}\", \"{password}\", \"{service}\"",
        port = target.port,
        user = target.user,
        password = target.password,
        service = target.service,
    );
    let script = format!(
        "shell = get_shell.connect_service(\"{}\", {login})\npc = shell.host_computer\npc.touch(\"/home/guest\", \"connect.src\")\npc.File(\"/home/guest/connect.src\").set_content(\"get_shell.connect_service(get_shell.host_computer.local_ip, {}).start_terminal\")\nshell.build(\"/home/guest/connect.src\", \"/home/guest\")\nshell.start_terminal\nprint \"back\"",
        target.address,
        login.replace('"', "\"\""),
    );

    let (output, error, world) =
        run_typing(&script, world, &["/home/guest/connect", "exit", "exit"]);

    assert_eq!(error, None);
    assert!(output.trim_end().ends_with("back"), "{output}");

    let addresses: Vec<_> = read_entries(&world, target.computer)
        .into_iter()
        .filter(|entry| entry.0 == 1)
        .map(|entry| entry.1)
        .collect();

    assert_eq!(addresses, [player_ip.clone(), player_ip]);
}

#[test]
fn should_not_log_a_local_terminal_or_one_that_runs_out_of_code() {
    let (world, target) = create_world_with_service();
    let player = world.handle.player();
    let local = "print get_shell.start_terminal";
    let custom = format!(
        "shell = get_shell.connect_service(\"{}\", {}, \"{}\", \"{}\", \"{}\")\npc = shell.host_computer\npc.touch(\"/home/guest\", \"bash.src\")\npc.File(\"/home/guest/bash.src\").set_content(\"print 1\")\nprint shell.build(\"/home/guest/bash.src\", \"/bin\")\nprint shell.start_terminal",
        target.address, target.port, target.user, target.password, target.service
    );

    let (_, error, after_local) = run_typing(local, world, &["exit"]);

    assert_eq!(error, None);
    assert_eq!(read_entries(&after_local, player), []);

    let (world, target) = create_world_with_service();
    let (output, error, after_custom) = run_typing(&custom, world, &[]);

    assert_eq!(error, None);
    assert!(
        output.trim_end().ends_with("1\n1"),
        "the custom bash ran: {output}"
    );
    assert!(
        read_entries(&after_custom, target.computer)
            .iter()
            .all(|entry| entry.0 != 1),
        "no close entry"
    );
}
