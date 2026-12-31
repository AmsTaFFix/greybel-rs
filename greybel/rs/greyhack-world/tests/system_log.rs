use greyhack_behaviour::{
    FileData, FileKind, LogAction, MAX_LOG_ENTRIES, PermissionSet, SYSTEM_LOG_PATH, format_date,
    parse_date,
};
use greyhack_world::{PlayerOptions, World, WorldOptions};
use greyhack_world_core::{ComputerId, NodeDraft};

use crate::support::read_computers;
use crate::support::system_log::{
    FIRST_DATE, SECOND_DATE, create_world_at, log_of, log_time, write,
};

#[tokio::test]
async fn should_append_an_entry_and_date_the_log_from_it() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Open, "1.2.3.4"))
        .await
        .unwrap();

    world.modules.routines.set_date(SECOND_DATE);
    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Shell, "5.6.7.8"))
        .await
        .unwrap();

    let log = log_of(&world, player).await;
    let entries: Vec<_> = log
        .content_log
        .iter()
        .map(|entry| (entry.action, entry.ip.as_str(), entry.fecha.as_str()))
        .collect();

    assert_eq!(
        entries,
        [
            (LogAction::Open, "1.2.3.4", FIRST_DATE),
            (LogAction::Shell, "5.6.7.8", SECOND_DATE)
        ]
    );
    assert_eq!(log.content_log[0].puerto, 22);
    assert_eq!(log_time(&world, player).await, parse_date(SECOND_DATE));
}

#[tokio::test]
async fn should_name_the_player_in_each_entry() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Open, "1.2.3.4"))
        .await
        .unwrap();

    let entry = &log_of(&world, player).await.content_log[0];

    assert_eq!(
        entry.player_net_id,
        world.modules.core.computers.logs.player_net_id()
    );
    assert_eq!(
        entry.token_trace,
        world.modules.core.computers.logs.token_trace()
    );
    assert_eq!(entry.player_net_id.len(), 32);
    assert!(!entry.tutorial);
}

#[tokio::test]
async fn should_create_a_missing_log_with_the_first_entry() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let log = world
        .modules
        .core
        .files
        .lookup
        .find_file(player, SYSTEM_LOG_PATH, false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&log)
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Remove, "1.2.3.4"))
        .await
        .unwrap();

    let log = world
        .modules
        .core
        .files
        .lookup
        .find_file(player, SYSTEM_LOG_PATH, false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(log.owner, "root");
    assert_eq!(log.group, "root");
    assert_eq!(log.permissions.as_str(), "-rwxr-xr-x");
    assert_eq!(log.data().unwrap().kind, FileKind::SystemLog);
    assert!(log.data().unwrap().is_binary());
    assert_eq!(log_of(&world, player).await.content_log.len(), 1);
    assert_eq!(log.timestamp, parse_date(FIRST_DATE));
}

#[tokio::test]
async fn should_set_root_and_var_permissions_on_log_creation() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let files = &world.modules.core.files;
    let log = files
        .lookup
        .find_file(player, SYSTEM_LOG_PATH, false)
        .await
        .unwrap()
        .unwrap();
    let root = files.lookup.find_root(player).await.unwrap().unwrap();
    let var = files
        .lookup
        .find_folder(player, "/var", false)
        .await
        .unwrap()
        .unwrap();
    let owner_only = PermissionSet::parse("drwx------").unwrap();

    files.changes.remove_node(&log).await.unwrap();
    files
        .changes
        .set_permissions(&[&root, &var], owner_only)
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Open, "1.2.3.4"))
        .await
        .unwrap();

    let root = files.lookup.find_root(player).await.unwrap().unwrap();
    let var = files
        .lookup
        .find_folder(player, "/var", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(root.permissions.as_str(), "drwxr-xr-x");
    assert_eq!(var.permissions.as_str(), "drwxr-xr-x");
}

#[tokio::test]
async fn should_preserve_folder_permissions_when_log_exists() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let files = &world.modules.core.files;
    let root = files.lookup.find_root(player).await.unwrap().unwrap();
    let owner_only = PermissionSet::parse("drwx------").unwrap();

    files
        .changes
        .set_permissions(&[&root], owner_only)
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Open, "1.2.3.4"))
        .await
        .unwrap();

    let root = files.lookup.find_root(player).await.unwrap().unwrap();

    assert_eq!(root.permissions.as_str(), "drwx------");
}

#[tokio::test]
async fn should_create_a_missing_var_folder() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let var = world
        .modules
        .core
        .files
        .lookup
        .find_folder(player, "/var", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&var)
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Open, "1.2.3.4"))
        .await
        .unwrap();

    let var = world
        .modules
        .core
        .files
        .lookup
        .find_folder(player, "/var", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(var.owner, "root");
    assert_eq!(var.permissions.as_str(), "drwxr-xr-x");
    assert!(var.timestamp < parse_date(FIRST_DATE));
    assert_eq!(log_of(&world, player).await.content_log.len(), 1);
}

#[tokio::test]
async fn should_replace_a_file_that_is_no_system_log() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let var = world
        .modules
        .core
        .files
        .lookup
        .find_folder(player, "/var", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &var,
            &NodeDraft::new_file(
                "system.log",
                "guest",
                PermissionSet::from_folder_flag(false),
                FileData::from_text("not a log"),
            ),
        )
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(player, &write(LogAction::Open, "1.2.3.4"))
        .await
        .unwrap();

    let log = world
        .modules
        .core
        .files
        .lookup
        .find_file(player, SYSTEM_LOG_PATH, false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(log.owner, "root");
    assert_eq!(log.data().unwrap().kind, FileKind::SystemLog);
    assert_eq!(log_of(&world, player).await.content_log.len(), 1);
}

#[tokio::test]
async fn should_keep_only_the_newest_entries() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();

    for index in 0..MAX_LOG_ENTRIES + 2 {
        world
            .modules
            .core
            .computers
            .logs
            .write_log(player, &write(LogAction::Open, &index.to_string()))
            .await
            .unwrap();
    }

    let log = log_of(&world, player).await;

    assert_eq!(log.content_log.len(), MAX_LOG_ENTRIES);
    assert_eq!(log.content_log[0].ip, "2");
}

#[tokio::test]
async fn should_log_a_shell_on_the_target_the_origin_and_its_router() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let router = world
        .modules
        .core
        .networks
        .topology
        .find_router_of(player)
        .await
        .unwrap()
        .unwrap();
    let target = ComputerId::new(router.id.number());
    let origin_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(player)
        .await
        .unwrap();
    let local_ip = world
        .modules
        .core
        .networks
        .topology
        .find_computer(player)
        .await
        .unwrap()
        .unwrap()
        .local_ip;

    world
        .modules
        .core
        .computers
        .logs
        .write_bounce_logs("9.9.9.9", 22, player, target)
        .await
        .unwrap();

    let target_log = log_of(&world, target).await.content_log;
    let origin_log = log_of(&world, player).await.content_log;

    assert_eq!(
        target_log.len(),
        2,
        "the router is the target and the origin's router"
    );
    assert_eq!(target_log[0].action, LogAction::Shell);
    assert_eq!(target_log[0].ip, origin_ip);
    assert_eq!(target_log[0].puerto, 22);
    assert_eq!(target_log[0].bounce_ip, "");
    assert_eq!(target_log[1].action, LogAction::Bounce);
    assert_eq!(target_log[1].ip, local_ip);
    assert_eq!(target_log[1].puerto, 0);
    assert_eq!(target_log[1].bounce_ip, origin_ip);
    assert_eq!(origin_log.len(), 1);
    assert_eq!(origin_log[0].action, LogAction::Bounce);
    assert_eq!(origin_log[0].ip, "9.9.9.9");
    assert_eq!(origin_log[0].bounce_ip, origin_ip);
    assert_eq!(format_date(log_time(&world, player).await), FIRST_DATE);
}

#[tokio::test]
async fn should_log_a_shell_across_networks() {
    let world = World::generate(&WorldOptions {
        seed: 7,
        networks: 1,
        player: PlayerOptions::default(),
    })
    .await
    .unwrap();

    world.modules.routines.set_date(FIRST_DATE);

    let player = world.handle.player();
    let origin_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(player)
        .await
        .unwrap();
    let mut target = None;

    for computer in read_computers(&world).await {
        if world
            .modules
            .core
            .networks
            .topology
            .read_public_ip(computer.id)
            .await
            .unwrap()
            != origin_ip
            && !greyhack_behaviour::is_device(computer.kind)
        {
            target = Some(computer.id);

            break;
        }
    }

    let target = target.expect("a computer of the other network");
    let target_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(target)
        .await
        .unwrap();
    let router = world
        .modules
        .core
        .networks
        .topology
        .find_router_of(player)
        .await
        .unwrap()
        .unwrap();
    let router = ComputerId::new(router.id.number());
    let local_ip = world
        .modules
        .core
        .networks
        .topology
        .find_computer(player)
        .await
        .unwrap()
        .unwrap()
        .local_ip;

    world
        .modules
        .core
        .computers
        .logs
        .write_bounce_logs("9.9.9.9", 22, player, target)
        .await
        .unwrap();

    let target_log = log_of(&world, target).await.content_log;
    let origin_log = log_of(&world, player).await.content_log;
    let router_log = log_of(&world, router).await.content_log;

    assert_eq!(target_log.len(), 1);
    assert_eq!(target_log[0].action, LogAction::Shell);
    assert_eq!(target_log[0].ip, origin_ip);
    assert_eq!(target_log[0].puerto, 22);
    assert_eq!(origin_log.len(), 1);
    assert_eq!(origin_log[0].action, LogAction::Bounce);
    assert_eq!(origin_log[0].ip, "9.9.9.9");
    assert_eq!(origin_log[0].bounce_ip, target_ip);
    assert_eq!(router_log.len(), 1);
    assert_eq!(router_log[0].action, LogAction::Bounce);
    assert_eq!(router_log[0].ip, local_ip);
    assert_eq!(router_log[0].bounce_ip, target_ip);
}
