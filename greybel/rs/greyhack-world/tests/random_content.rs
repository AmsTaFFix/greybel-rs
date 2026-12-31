use greyhack_behaviour::{DeviceKind, FileKind, PermissionSet};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_assets::WorldItemTable;
use greyhack_world_creation::NetworkOptions;

use crate::support::random_content::{generate_world_with_computers, random_files};
use crate::support::read_computers;

#[tokio::test]
async fn should_add_random_files_to_the_homes_of_generated_computers() {
    let (world, computers) = generate_world_with_computers(60).await;
    let items = WorldItemTable::load();
    let mut kinds = std::collections::BTreeSet::new();
    let mut computers_with_files = 0;

    for computer in computers {
        let files = random_files(&world, computer).await;

        computers_with_files += usize::from(!files.is_empty());
        assert!(files.len() <= 4, "{files:?}");

        for (path, kind, owner, group, permissions) in files {
            let (home_path, name) = path.rsplit_once('/').unwrap();

            assert_eq!(home_path, format!("/home/{owner}"));
            assert_eq!(group, owner);
            assert_eq!(permissions, PermissionSet::from_folder_flag(false).as_str());

            match kind {
                FileKind::ChatLog => assert!(
                    name.starts_with("chat")
                        && std::path::Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
                ),
                FileKind::Pdf => assert!(
                    items
                        .texts
                        .iter()
                        .chain(&items.neurobox_texts)
                        .any(|item| item.name == name)
                ),
                _ => assert!(items.images.iter().any(|item| item.name == name)),
            }

            kinds.insert(kind.code());
        }
    }

    // Half of the computers draw the file branch, three in ten an image.
    assert!(computers_with_files > 10, "{computers_with_files}");
    assert!(kinds.len() >= 2, "{kinds:?}");
}

#[tokio::test]
async fn should_add_the_same_random_files_to_the_same_world() {
    let (first_world, computers) = generate_world_with_computers(12).await;
    let (second_world, _) = generate_world_with_computers(12).await;

    for computer in computers {
        assert_eq!(
            random_files(&first_world, computer).await,
            random_files(&second_world, computer).await
        );
    }
}

#[tokio::test]
async fn should_add_random_content_to_planned_networks_but_not_to_devices() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    for _ in 0..12 {
        world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions::default())
            .await
            .unwrap();
    }

    let mut device_count = 0;
    let mut computers_with_files = 0;
    let mut conversation_count = 0;

    for computer in read_computers(&world).await {
        let files = random_files(&world, computer.id).await;

        match computer.kind {
            DeviceKind::Computer => {
                computers_with_files += usize::from(!files.is_empty());

                for npc in world.modules.npcs.npcs.npcs_on(computer.id).await.unwrap() {
                    let address = world
                        .modules
                        .npcs
                        .mail
                        .mail_address(npc.person)
                        .await
                        .unwrap()
                        .unwrap();
                    let inbox = world
                        .modules
                        .npcs
                        .mail
                        .mail_account(&address)
                        .await
                        .unwrap()
                        .unwrap()
                        .inbox;

                    for mail in inbox {
                        assert_eq!(mail.subject, "RE: stuff");
                        assert!(!mail.replies.is_empty());
                        assert!(mail.from.contains('@'));
                        conversation_count += 1;
                    }
                }
            }
            DeviceKind::Camera
            | DeviceKind::Fridge
            | DeviceKind::Microwave
            | DeviceKind::Smartphone => {
                device_count += 1;
                assert!(files.is_empty());
            }
            _ => {}
        }
    }

    assert!(device_count > 0);
    assert!(computers_with_files > 0);
    assert!(conversation_count > 0);
}

#[tokio::test]
async fn should_regenerate_the_random_files_when_an_admin_restores_a_computer() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let mut target = None;

    for _ in 0..40 {
        let router = world
            .modules
            .creation
            .network_generation
            .add_network(&NetworkOptions {
                computers: Some(3),
                ..NetworkOptions::default()
            })
            .await
            .unwrap();

        for candidate in read_computers(&world).await {
            if candidate.router == Some(router)
                && !world
                    .modules
                    .npcs
                    .npcs
                    .npcs_on(candidate.id)
                    .await
                    .unwrap()
                    .is_empty()
                && !random_files(&world, candidate.id).await.is_empty()
            {
                target = Some(candidate.id);
            }
        }

        if target.is_some() {
            break;
        }
    }

    let computer = target.expect("a computer with NPCs and random files");
    let files_before = random_files(&world, computer).await;

    // A missing /lib is one of the game's ShouldRestore triggers (`RedGlobal.ShouldRestore`).
    let lib = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/lib", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&lib)
        .await
        .unwrap();

    for (path, ..) in &files_before {
        let file = world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, path, false)
            .await
            .unwrap()
            .unwrap();

        world
            .modules
            .core
            .files
            .changes
            .remove_node(&file)
            .await
            .unwrap();
    }

    assert!(random_files(&world, computer).await.is_empty());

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

    assert_eq!(random_files(&world, computer).await, files_before);
}
