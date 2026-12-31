use greyhack_behaviour::{FileKind, LibraryKind};
use greyhack_world::World;
use greyhack_world_creation::{ComputerOptions, NetworkOptions};
use greyhack_world_libraries::LibraryReportFailure;

use crate::support::library_updates::{
    FTP_PATH, SSH, SSH_PATH, create_library, create_network_with_versions, create_world,
    ssh_port_version, version_of,
};
use crate::support::{read_computers, read_router, save_copy};

#[tokio::test]
async fn should_update_the_older_library_files_of_the_network_to_the_reported_library() {
    let mut world = create_world().await;
    let (public_ip, network_computers) =
        create_network_with_versions(&mut world, &["1.0.0", "1.5.0", "2.0.0"]).await;
    let (other_ip, other_computers) = create_network_with_versions(&mut world, &["1.0.0"]).await;
    let ftp_before = version_of(&world, network_computers[0], FTP_PATH).await;

    assert_ne!(public_ip, other_ip);

    let report_result = world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, SSH)
        .await
        .unwrap();

    assert_eq!(report_result, Some(Ok(())));
    assert_eq!(
        version_of(&world, network_computers[0], SSH_PATH).await,
        "2.0.0"
    );
    assert_eq!(
        version_of(&world, network_computers[1], SSH_PATH).await,
        "2.0.0"
    );
    assert_eq!(
        version_of(&world, network_computers[2], SSH_PATH).await,
        "2.0.0"
    );
    assert_eq!(
        version_of(&world, network_computers[0], FTP_PATH).await,
        ftp_before
    );
    assert_eq!(
        version_of(&world, other_computers[0], SSH_PATH).await,
        "1.0.0"
    );
}

#[tokio::test]
async fn should_not_apply_a_report_again_when_another_library_is_reported() {
    let mut world = create_world().await;
    let (public_ip, network_computers) =
        create_network_with_versions(&mut world, &["1.0.0", "2.0.0"]).await;

    world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, SSH)
        .await
        .unwrap();

    assert_eq!(
        version_of(&world, network_computers[0], SSH_PATH).await,
        "2.0.0"
    );
    assert!(
        world
            .modules
            .core
            .computers
            .hardware
            .set_library_version(network_computers[0], SSH_PATH, "1.0.0")
            .await
            .unwrap()
    );

    let report_result = world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, "libftp.so")
        .await
        .unwrap();

    assert_eq!(report_result, Some(Ok(())));
    assert_eq!(
        version_of(&world, network_computers[0], SSH_PATH).await,
        "1.0.0"
    );
}

#[tokio::test]
async fn should_give_the_files_the_reported_library_with_its_weaknesses() {
    let mut world = create_world().await;
    let (public_ip, network_computers) =
        create_network_with_versions(&mut world, &["1.0.0", "2.0.0"]).await;
    let newest_library = world
        .modules
        .libraries
        .generator
        .latest_full_library(LibraryKind::Ssh)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, SSH)
        .await
        .unwrap();

    let updated_library = world
        .modules
        .libraries
        .generator
        .full_file_library(network_computers[0], SSH_PATH, false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(updated_library, newest_library);
    assert!(!updated_library.zones.is_empty());
}

#[tokio::test]
async fn should_report_nothing_for_a_missing_network_or_an_unknown_library() {
    let mut world = create_world().await;
    let (public_ip, network_computers) =
        create_network_with_versions(&mut world, &["1.0.0", "2.0.0"]).await;

    let missing_network_report = world
        .modules
        .libraries
        .updates
        .report_library_update("1.2.3.4", SSH)
        .await
        .unwrap();
    let unknown_library_report = world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, "libnothing.so")
        .await
        .unwrap();
    let report_without_suffix = world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, "libssh")
        .await
        .unwrap();

    assert_eq!(missing_network_report, None);
    assert_eq!(
        unknown_library_report,
        Some(Err(LibraryReportFailure::UnknownLibrary))
    );
    assert_eq!(
        report_without_suffix,
        Some(Err(LibraryReportFailure::UnknownLibrary))
    );
    assert_eq!(
        version_of(&world, network_computers[0], SSH_PATH).await,
        "1.0.0"
    );
}

#[tokio::test]
async fn should_not_update_the_player_computer() {
    let world = create_world().await;
    let player = world.handle.player();
    let player_ip = {
        let player_computer = read_computers(&world)
            .await
            .into_iter()
            .find(|computer| computer.id == player)
            .expect("the player computer");

        read_router(&world, player_computer.router.expect("the player's router"))
            .await
            .public_ip
    };
    let version_before = version_of(&world, player, SSH_PATH).await;

    world
        .modules
        .libraries
        .updates
        .register_library(&create_library(LibraryKind::Ssh, "7.0.0"))
        .await
        .unwrap();

    let report_result = world
        .modules
        .libraries
        .updates
        .report_library_update(&player_ip, SSH)
        .await
        .unwrap();

    assert_eq!(report_result, Some(Ok(())));
    assert_eq!(version_of(&world, player, SSH_PATH).await, version_before);
}

#[tokio::test]
async fn should_start_the_computers_made_after_a_report_with_the_reported_library() {
    let mut world = create_world().await;
    let (public_ip, _) = create_network_with_versions(&mut world, &["1.0.0", "2.0.0"]).await;
    let router_id = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&public_ip)
        .await
        .unwrap()
        .unwrap()
        .id;
    let (other_ip, _) = create_network_with_versions(&mut world, &[]).await;
    let other_router = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&other_ip)
        .await
        .unwrap()
        .unwrap()
        .id;
    let options = ComputerOptions {
        services: Some(vec!["ssh".to_owned()]),
        ..ComputerOptions::default()
    };

    world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, SSH)
        .await
        .unwrap();

    let created_computer = world
        .modules
        .creation
        .network_generation
        .add_computer_to(router_id, &options)
        .await
        .unwrap()
        .unwrap();
    let elsewhere_computer = world
        .modules
        .creation
        .network_generation
        .add_computer_to(other_router, &options)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        version_of(&world, created_computer, SSH_PATH).await,
        "2.0.0"
    );
    assert_eq!(ssh_port_version(&world, created_computer).await, "2.0.0");
    assert_ne!(
        version_of(&world, elsewhere_computer, SSH_PATH).await,
        "2.0.0"
    );
}

#[tokio::test]
async fn should_keep_the_reported_libraries_when_the_world_is_loaded() {
    let mut world = create_world().await;
    let (public_ip, _) = create_network_with_versions(&mut world, &["1.0.0", "2.0.0"]).await;
    let router_id = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&public_ip)
        .await
        .unwrap()
        .unwrap()
        .id;

    world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, SSH)
        .await
        .unwrap();

    let database = save_copy(&mut world).await;
    let loaded_world = World::load(&database).await.unwrap();

    let created_computer = loaded_world
        .modules
        .creation
        .network_generation
        .add_computer_to(
            router_id,
            &ComputerOptions {
                services: Some(vec!["ssh".to_owned()]),
                ..ComputerOptions::default()
            },
        )
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        version_of(&loaded_world, created_computer, SSH_PATH).await,
        "2.0.0"
    );
}

#[tokio::test]
async fn should_regenerate_a_computer_with_the_reported_library_when_an_admin_restores_it() {
    let world = create_world().await;
    let mut target = None;

    for _ in 0..40 {
        let router_id = world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                computers: Some(3),
                ..NetworkOptions::default()
            })
            .await
            .unwrap();
        let public_ip = read_router(&world, router_id).await.public_ip;

        for candidate in read_computers(&world).await {
            if candidate.router == Some(router_id)
                && !world
                    .modules
                    .npcs
                    .npcs
                    .npcs_on(candidate.id)
                    .await
                    .unwrap()
                    .is_empty()
                && world
                    .modules
                    .core
                    .files
                    .lookup
                    .find_folder(candidate.id, "/lib", false)
                    .await
                    .unwrap()
                    .is_some()
            {
                target = Some((public_ip.clone(), candidate.id));
            }
        }

        if target.is_some() {
            break;
        }
    }

    let (public_ip, computer) = target.expect("a computer with NPCs and libraries");
    let folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/lib", false)
        .await
        .unwrap()
        .unwrap();
    let (name, kind) = world
        .modules
        .core
        .files
        .lookup
        .list_files(&folder)
        .await
        .unwrap()
        .into_iter()
        .find_map(|file| {
            let is_library = file
                .data()
                .is_some_and(|data| data.kind == FileKind::Library);

            LibraryKind::from_file_name(file.name())
                .filter(|_| is_library)
                .map(|kind| (file.name().to_owned(), kind))
        })
        .expect("a library file");

    world
        .modules
        .libraries
        .updates
        .register_library(&create_library(kind, "9.0.0"))
        .await
        .unwrap();
    world
        .modules
        .libraries
        .updates
        .report_library_update(&public_ip, &name)
        .await
        .unwrap();

    let path = format!("/lib/{name}");

    assert_eq!(version_of(&world, computer, &path).await, "9.0.0");

    // A missing /lib is one of the game's ShouldRestore triggers (`RedGlobal.ShouldRestore`).
    world
        .modules
        .core
        .files
        .changes
        .remove_node(&folder)
        .await
        .unwrap();

    for _ in 0..400 {
        let now = world.handle.time_seconds();
        let Some(next_due_time) = world.modules.routines.next_due_time().await.unwrap() else {
            break;
        };

        world.tick(next_due_time.saturating_sub(now)).await.unwrap();

        if world
            .modules
            .core
            .files
            .lookup
            .find_folder(computer, "/lib", false)
            .await
            .unwrap()
            .is_some()
        {
            break;
        }
    }

    assert_eq!(version_of(&world, computer, &path).await, "9.0.0");
}
