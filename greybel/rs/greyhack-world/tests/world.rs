use greyhack_behaviour::{FileData, KERNEL_ROUTER_PATH, PermissionSet, ROOT_USER, ServiceId};
use greyhack_world::World;
use greyhack_world_core::{Login, NodeDraft, StartupFailure};

use crate::support::world::capture_snapshot;
use crate::support::{
    change_computer, change_router, create_world_options, has_computer, read_computer, read_router,
    read_routers, save_copy,
};

#[tokio::test]
async fn should_build_the_same_world_from_the_same_seed() {
    let options = create_world_options(42, 4);
    let first_world = World::generate(&options).await.unwrap();
    let second_world = World::generate(&options).await.unwrap();

    assert_eq!(
        capture_snapshot(&first_world).await,
        capture_snapshot(&second_world).await
    );
}

#[tokio::test]
async fn should_build_different_worlds_from_different_seeds() {
    let first_world = World::generate(&create_world_options(42, 4)).await.unwrap();
    let second_world = World::generate(&create_world_options(43, 4)).await.unwrap();

    assert_ne!(
        capture_snapshot(&first_world).await,
        capture_snapshot(&second_world).await
    );
}

#[tokio::test]
async fn should_report_the_kernel_library_version_of_every_router() {
    let world = World::generate(&create_world_options(42, 4)).await.unwrap();

    for router in read_routers(&world).await {
        let kernel = world
            .modules
            .core
            .networks
            .routers
            .find_kernel_library(router.id)
            .await
            .unwrap()
            .expect("a kernel library");

        assert_eq!(
            world
                .modules
                .core
                .networks
                .routers
                .read_kernel_version(router.id)
                .await
                .unwrap(),
            Some(kernel.version)
        );
    }
}

#[tokio::test]
async fn should_reject_a_kernel_path_linked_to_another_library() {
    let world = World::generate(&create_world_options(42, 4)).await.unwrap();
    let router = read_routers(&world).await[0].id;
    let files = &world.modules.core.files;
    let kernel = files
        .lookup
        .find_file(router.computer(), KERNEL_ROUTER_PATH, false)
        .await
        .unwrap()
        .unwrap();
    let http = files
        .lookup
        .find_file(router.computer(), "/lib/libhttp.so", false)
        .await
        .unwrap()
        .unwrap();

    files
        .scripts
        .rename_entry(&kernel, ROOT_USER, "old_kernel.so")
        .await
        .unwrap()
        .unwrap();
    files
        .scripts
        .symlink_entry(&http, ROOT_USER, "/lib", "kernel_router.so")
        .await
        .unwrap()
        .unwrap();

    let core = &world.modules.core;

    assert_eq!(
        core.networks
            .routers
            .read_kernel_version(router)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        core.computers
            .startup
            .list_startup_failures(router.computer())
            .await
            .unwrap(),
        vec![StartupFailure::InvalidFile(KERNEL_ROUTER_PATH)]
    );
}

#[tokio::test]
async fn should_read_the_kernel_through_a_link_to_a_kernel() {
    let world = World::generate(&create_world_options(42, 4)).await.unwrap();
    let router = read_routers(&world).await[0].id;
    let files = &world.modules.core.files;
    let kernel = files
        .lookup
        .find_file(router.computer(), KERNEL_ROUTER_PATH, false)
        .await
        .unwrap()
        .unwrap();
    let boot_kernel = files
        .scripts
        .move_entry(&kernel, ROOT_USER, "/boot", "kernel_router.so")
        .await
        .unwrap()
        .unwrap();

    files
        .scripts
        .symlink_entry(&boot_kernel, ROOT_USER, "/lib", "kernel_router.so")
        .await
        .unwrap()
        .unwrap();

    let routers = &world.modules.core.networks.routers;

    assert_eq!(
        routers
            .find_kernel_file(router)
            .await
            .unwrap()
            .map(|file| file.path),
        Some("/boot/kernel_router.so".to_owned())
    );
    assert!(routers.read_kernel_version(router).await.unwrap().is_some());
}

#[tokio::test]
async fn should_restore_the_whole_world_from_a_database() {
    let mut world = World::generate(&create_world_options(7, 4)).await.unwrap();
    let expected_snapshot = capture_snapshot(&world).await;
    let database = save_copy(&mut world).await;
    let restored_world = World::load(&database).await.unwrap();

    assert_eq!(capture_snapshot(&restored_world).await, expected_snapshot);
}

#[tokio::test]
async fn should_restore_the_random_state_from_a_database() {
    let mut world = World::generate(&create_world_options(7, 4)).await.unwrap();
    let database = save_copy(&mut world).await;
    let restored_world = World::load(&database).await.unwrap();
    let original_router = world
        .modules
        .creation
        .network_generation
        .add_network(&greyhack_world_creation::NetworkOptions::default())
        .await
        .unwrap();
    let restored_router = restored_world
        .modules
        .creation
        .network_generation
        .add_network(&greyhack_world_creation::NetworkOptions::default())
        .await
        .unwrap();

    assert_eq!(
        read_router(&world, original_router).await,
        read_router(&restored_world, restored_router).await
    );
}

#[tokio::test]
async fn should_find_a_persisted_wallet_by_user_with_its_balance_and_login() {
    let mut world = World::new(&greyhack_world::PlayerOptions::default())
        .await
        .unwrap();
    let wallet = world
        .modules
        .economy
        .wallets
        .add_wallet("alice", "pw", "0000", "test")
        .await
        .unwrap();

    world
        .modules
        .economy
        .wallets
        .set_balance(wallet, "Ether", 5.0)
        .await
        .unwrap();

    let database = save_copy(&mut world).await;
    let world = World::load(&database).await.unwrap();
    let found_wallet = world
        .modules
        .economy
        .wallets
        .wallet_by_user("alice")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(found_wallet.id, wallet);
    assert_eq!(
        world
            .modules
            .economy
            .wallets
            .balance(wallet, "Ether")
            .await
            .unwrap(),
        Some(5.0)
    );
    assert_eq!(
        world
            .modules
            .economy
            .wallets
            .login_wallet("alice", "pw")
            .await
            .unwrap(),
        Some(wallet)
    );
}

#[tokio::test]
async fn should_give_a_new_wallet_an_id_of_its_own_after_a_reload() {
    let mut world = World::new(&greyhack_world::PlayerOptions::default())
        .await
        .unwrap();
    let first_wallet = world
        .modules
        .economy
        .wallets
        .add_wallet("alice", "pw", "0000", "test")
        .await
        .unwrap();
    let database = save_copy(&mut world).await;
    let world = World::load(&database).await.unwrap();

    let second_wallet = world
        .modules
        .economy
        .wallets
        .add_wallet("bob", "pw", "0000", "test")
        .await
        .unwrap();

    assert_ne!(first_wallet, second_wallet);
}

#[tokio::test]
async fn should_delete_a_coin_from_persisted_wallet_balances() {
    let mut world = World::new(&greyhack_world::PlayerOptions::default())
        .await
        .unwrap();
    let wallet = world
        .modules
        .economy
        .wallets
        .add_wallet("alice", "pw", "0000", "test")
        .await
        .unwrap();

    world
        .modules
        .economy
        .wallets
        .set_balance(wallet, "Ether", 5.0)
        .await
        .unwrap();
    world
        .modules
        .economy
        .wallets
        .set_balance(wallet, "Bitcoin", 2.0)
        .await
        .unwrap();

    let database = save_copy(&mut world).await;
    let mut world = World::load(&database).await.unwrap();
    let is_deleted = world
        .modules
        .economy
        .mine_jobs
        .delete_coin("Ether")
        .await
        .unwrap();
    let database = save_copy(&mut world).await;
    let world = World::load(&database).await.unwrap();

    assert!(is_deleted);
    assert_eq!(
        world
            .modules
            .economy
            .wallets
            .balance(wallet, "Ether")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        world
            .modules
            .economy
            .wallets
            .balance(wallet, "Bitcoin")
            .await
            .unwrap(),
        Some(2.0)
    );
}

#[tokio::test]
async fn should_give_every_network_a_unique_public_address() {
    let world = World::generate(&create_world_options(1, 50)).await.unwrap();
    let mut public_ips: Vec<String> = read_routers(&world)
        .await
        .into_iter()
        .map(|router| router.public_ip)
        .collect();
    let count = public_ips.len();

    public_ips.sort_unstable();
    public_ips.dedup();
    assert_eq!(public_ips.len(), count);
    assert_eq!(count, 51);
}

#[tokio::test]
async fn should_give_every_device_a_unique_lan_address() {
    let world = World::generate(&create_world_options(1, 50)).await.unwrap();

    for router in read_routers(&world).await {
        let mut lan_ips = Vec::new();

        for id in world
            .modules
            .core
            .networks
            .topology
            .list_devices(router.id)
            .await
            .unwrap()
        {
            lan_ips.push(read_computer(&world, id).await.local_ip);
        }

        let device_count = lan_ips.len();

        lan_ips.sort_unstable();
        lan_ips.dedup();
        assert_eq!(lan_ips.len(), device_count);
        assert!(!lan_ips.contains(&router.local_ip));
    }
}

#[tokio::test]
async fn should_remove_a_network_with_its_computers_and_database_rows() {
    let mut world = World::generate(&create_world_options(3, 4)).await.unwrap();
    let router = read_routers(&world).await.swap_remove(1);
    let devices = world
        .modules
        .core
        .networks
        .topology
        .list_devices(router.id)
        .await
        .unwrap();
    let is_removed = world
        .modules
        .economy
        .bank
        .remove_network(&router.public_ip)
        .await
        .unwrap();

    assert!(is_removed);
    assert!(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&router.public_ip)
            .await
            .unwrap()
            .is_none()
    );

    for id in &devices {
        assert!(!has_computer(&world, *id).await);
    }

    let database = save_copy(&mut world).await;
    let restored_world = World::load(&database).await.unwrap();

    assert!(
        restored_world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&router.public_ip)
            .await
            .unwrap()
            .is_none()
    );

    for id in devices {
        assert!(!has_computer(&restored_world, id).await);
        assert_eq!(
            restored_world
                .modules
                .core
                .files
                .sizes
                .count_files(id)
                .await
                .unwrap(),
            0
        );
    }
}

#[tokio::test]
async fn should_not_remove_the_network_of_the_player() {
    let world = World::generate(&create_world_options(3, 4)).await.unwrap();
    let router = read_routers(&world).await.swap_remove(1);

    world
        .modules
        .economy
        .bank
        .remove_network(&router.public_ip)
        .await
        .unwrap();

    let player_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(world.handle.player())
        .await
        .unwrap();
    let is_removed = world
        .modules
        .economy
        .bank
        .remove_network(&player_ip)
        .await
        .unwrap();

    assert!(!is_removed);
}

#[tokio::test]
async fn should_persist_edits_across_a_database_reload() {
    let mut world = World::new(&greyhack_world::PlayerOptions::default())
        .await
        .unwrap();
    let player = world.handle.player();
    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(player, "/home", true)
        .await
        .unwrap()
        .unwrap();
    let notes = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &home_folder,
            &NodeDraft::new_folder("notes", "root", PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();
    let mut todo = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &notes,
            &NodeDraft::new_file(
                "todo.txt",
                "root",
                PermissionSet::from_folder_flag(false),
                FileData::from_text("first"),
            ),
        )
        .await
        .unwrap();

    todo.data_mut().unwrap().content = "second".to_owned();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&todo)
        .await
        .unwrap();
    change_computer(&mut world, player, |computer| {
        computer.name = "renamed".to_owned();
    })
    .await;
    world
        .modules
        .core
        .computers
        .users
        .add_user(player, "guest2", "password")
        .await
        .unwrap()
        .unwrap();

    let router_id = read_computer(&world, player).await.router.unwrap();

    change_router(&mut world, router_id, |router| {
        router.firewall_active = false;
    })
    .await;
    world
        .modules
        .economy
        .bank
        .add_bank("12345678", "password", 50.0)
        .await
        .unwrap();
    world
        .modules
        .npcs
        .mail
        .add_mail_account("new@mail.com", "password")
        .await
        .unwrap();
    world
        .modules
        .npcs
        .mail
        .deliver_mail("new@mail.com", "someone@mail.com", "Hello", "A mail.")
        .await
        .unwrap();
    world
        .modules
        .services
        .installer
        .install_service(player, ServiceId::Ssh, "1.0.0")
        .await
        .unwrap();

    let database = save_copy(&mut world).await;
    let restored_world = World::load(&database).await.unwrap();

    assert_eq!(read_computer(&restored_world, player).await.name, "renamed");
    assert_eq!(
        restored_world
            .modules
            .core
            .files
            .lookup
            .read_content(player, "/home/notes/todo.txt", true)
            .await
            .unwrap(),
        Some("second".to_owned())
    );
    assert!(
        restored_world
            .modules
            .core
            .computers
            .users
            .check_password(player, "guest2", "password")
            .await
            .unwrap()
    );
    assert!(
        !read_router(&restored_world, router_id)
            .await
            .firewall_active
    );
    assert_eq!(
        restored_world
            .modules
            .economy
            .bank
            .bank_account("12345678")
            .await
            .unwrap()
            .unwrap()
            .money,
        50.0
    );
    assert_eq!(
        restored_world
            .modules
            .npcs
            .mail
            .authenticate_mail_account("new@mail.com", "password")
            .await
            .unwrap(),
        Login::Valid
    );
    assert!(
        restored_world
            .modules
            .core
            .computers
            .processes
            .has_service(player, ServiceId::Ssh)
            .await
            .unwrap()
    );
}
