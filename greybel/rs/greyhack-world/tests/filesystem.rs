use greyhack_behaviour::{
    FileData, MAX_FILES, MAX_FILES_PER_FOLDER, Permission, PermissionSet, ROOT_USER, parse_date,
};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{FileFailure, NodeDraft, ScriptFileFailure};
use greyhack_world_creation::DeviceLayout;
use greyhack_world_services::AptFailure;

use crate::support::filesystem::{
    add_source_file, create_computers_for_copy, create_world_with_tree,
};

#[tokio::test]
async fn should_print_the_paths_of_found_nodes() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();
    let notes = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/home/bob/notes.txt", true)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(user.path, "/home/bob");
    assert_eq!(notes.path, "/home/bob/notes.txt");
}

#[tokio::test]
async fn should_find_folders_by_path() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();
    let lookups = [
        ("home/bob", true),
        ("/home/bob/", true),
        ("/nope", true),
        ("/link", true),
        ("/link", false),
    ];
    let mut found_folders = Vec::new();

    for (path, follow) in lookups {
        found_folders.push(
            world
                .modules
                .core
                .files
                .lookup
                .find_folder(computer, path, follow)
                .await
                .unwrap(),
        );
    }

    let [
        relative_lookup,
        trailing_slash_lookup,
        missing_lookup,
        followed_link,
        unfollowed_link,
    ]: [Option<_>; 5] = found_folders.try_into().unwrap();

    assert_eq!(relative_lookup, Some(user.clone()));
    assert_eq!(trailing_slash_lookup, Some(user.clone()));
    assert_eq!(missing_lookup, None);
    assert_eq!(followed_link, Some(user.clone()));
    assert_ne!(unfollowed_link, Some(user));
}

#[tokio::test]
async fn should_find_an_entry_by_path() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();
    let entry = world
        .modules
        .core
        .files
        .lookup
        .find_entry(computer, "/home/bob", true)
        .await
        .unwrap();

    assert_eq!(entry, Some(user));
}

#[tokio::test]
async fn should_find_a_file_through_a_symlink() {
    let (world, computer) = create_world_with_tree().await;
    let notes = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/home/bob/notes.txt", true)
        .await
        .unwrap()
        .unwrap();
    let found_file = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/link/notes.txt", true)
        .await
        .unwrap();

    assert_eq!(found_file, Some(notes));
}

#[tokio::test]
async fn should_replace_a_file_when_adding_a_folder_of_its_name() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();
    let count_before = world
        .modules
        .core
        .files
        .sizes
        .count_files(computer)
        .await
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &user,
            &NodeDraft::new_folder("notes.txt", "bob", PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .files
            .lookup
            .list_files(&user)
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        world
            .modules
            .core
            .files
            .lookup
            .list_folders(&user)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        world
            .modules
            .core
            .files
            .sizes
            .count_files(computer)
            .await
            .unwrap(),
        count_before
    );
}

#[tokio::test]
async fn should_free_the_nodes_of_a_removed_folder() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &user,
            &NodeDraft::new_folder("notes.txt", "bob", PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();

    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home", true)
        .await
        .unwrap()
        .unwrap();
    let count_before = world
        .modules
        .core
        .files
        .sizes
        .count_files(computer)
        .await
        .unwrap();
    let removed_count = world
        .modules
        .core
        .files
        .sizes
        .count_descendants(&home_folder)
        .await
        .unwrap()
        + 1;

    world
        .modules
        .core
        .files
        .changes
        .remove_node(&home_folder)
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .files
            .lookup
            .find_folder(computer, "/home/bob", true)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        world
            .modules
            .core
            .files
            .sizes
            .count_files(computer)
            .await
            .unwrap(),
        count_before - removed_count
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_folder(computer, "/link", false)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_copy_a_folder() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();
    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .copy_node(&user, &root, "copy")
        .await
        .unwrap();

    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/copy/notes.txt", true)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/home/bob/notes.txt", true)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_move_a_folder() {
    let (world, computer) = create_world_with_tree().await;
    let user = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", true)
        .await
        .unwrap()
        .unwrap();
    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .copy_node(&user, &root, "copy")
        .await
        .unwrap();

    let copy = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/copy", true)
        .await
        .unwrap()
        .unwrap();
    let tmp = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &root,
            &NodeDraft::new_folder("tmp", "root", PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();

    world
        .modules
        .core
        .files
        .changes
        .move_node(&copy, &tmp, "moved")
        .await
        .unwrap();

    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_folder(computer, "/copy", true)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/tmp/moved/notes.txt", true)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_reject_file_creation_and_symlinks_without_free_space() {
    let mut layout = crate::support::layout::create_layout();

    for node in &mut layout.nodes {
        if let DeviceLayout::Computer(computer) = &mut node.device
            && computer.is_player
        {
            computer.hardware.hard_disks[0].size_mb = -1.0;
        }
    }

    let world = World::new(&PlayerOptions {
        network: Some(layout),
        ..PlayerOptions::default()
    })
    .await
    .unwrap();
    let computer = world.handle.player();
    let available_mb = world
        .modules
        .core
        .files
        .sizes
        .calculate_available_storage_mb(computer)
        .await
        .unwrap();

    assert!(available_mb < 0.0, "available storage: {available_mb}");

    let touch_result = world
        .modules
        .core
        .files
        .scripts
        .touch_file(computer, ROOT_USER, "/", "new")
        .await
        .unwrap();

    assert!(
        matches!(
            touch_result,
            Some(Err(ScriptFileFailure::File(FileFailure::DiskFull)))
        ),
        "{touch_result:?}"
    );

    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .unwrap();
    let target = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &root,
            &NodeDraft::new_file(
                "target",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_text(""),
            ),
        )
        .await
        .unwrap();
    let symlink_result = world
        .modules
        .core
        .files
        .scripts
        .symlink_entry(&target, ROOT_USER, "/", "link")
        .await
        .unwrap();

    assert!(matches!(
        symlink_result,
        Err(ScriptFileFailure::File(FileFailure::DiskFull))
    ));
}

#[tokio::test]
async fn should_reject_a_copy_that_exceeds_the_destination_free_space() {
    let (mut world, source, destination) = create_computers_for_copy().await;

    add_source_file(
        &mut world,
        source,
        FileData::from_binary_size(10_000_000_001),
    )
    .await;

    let source_node = world
        .modules
        .core
        .files
        .lookup
        .find_file(source, "/source.txt", false)
        .await
        .unwrap()
        .unwrap();
    let source_size = world
        .modules
        .core
        .files
        .sizes
        .calculate_size(&source_node, false)
        .await
        .unwrap();
    let free_mb = world
        .modules
        .core
        .files
        .sizes
        .calculate_available_storage_mb(destination)
        .await
        .unwrap();

    assert_eq!(source_size, 10_000_000_001);
    assert!(
        10_000.000_001 > free_mb,
        "destination free space: {free_mb} MB"
    );

    let result = world
        .modules
        .core
        .files
        .changes
        .copy_between(
            (source, ROOT_USER),
            "/source.txt",
            (destination, ROOT_USER),
            "/",
        )
        .await
        .unwrap();

    assert_eq!(result, Err(FileFailure::DiskFull));
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(destination, "/source.txt", false)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn should_count_destination_folders_toward_the_copy_entry_limit() {
    let (mut world, source, destination) = create_computers_for_copy().await;

    add_source_file(&mut world, source, FileData::from_text("source")).await;

    let target = world
        .modules
        .core
        .files
        .lookup
        .find_root(destination)
        .await
        .unwrap()
        .unwrap();

    for index in 0..=MAX_FILES_PER_FOLDER {
        world
            .modules
            .libraries
            .generator
            .add_full_node(
                &target,
                &NodeDraft::new_folder(
                    &format!("folder-{index}"),
                    ROOT_USER,
                    PermissionSet::from_folder_flag(true),
                ),
            )
            .await
            .unwrap();
    }

    let result = world
        .modules
        .core
        .files
        .changes
        .copy_between(
            (source, ROOT_USER),
            "/source.txt",
            (destination, ROOT_USER),
            "/",
        )
        .await
        .unwrap();

    assert_eq!(result, Err(FileFailure::FolderFull));
}

#[tokio::test]
async fn should_reject_a_copy_that_exceeds_the_destination_global_node_limit() {
    let (mut world, source, destination) = create_computers_for_copy().await;

    add_source_file(&mut world, source, FileData::from_text("source")).await;

    let target = world
        .modules
        .core
        .files
        .lookup
        .find_root(destination)
        .await
        .unwrap()
        .unwrap();
    let filler = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &target,
            &NodeDraft::new_folder("filler", ROOT_USER, PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();
    let mut index = 0;

    while world
        .modules
        .core
        .files
        .sizes
        .count_files(destination)
        .await
        .unwrap()
        < MAX_FILES
    {
        world
            .modules
            .libraries
            .generator
            .add_full_node(
                &filler,
                &NodeDraft::new_file(
                    &format!("file-{index}"),
                    ROOT_USER,
                    PermissionSet::from_folder_flag(false),
                    FileData::default(),
                ),
            )
            .await
            .unwrap();
        index += 1;
    }

    let result = world
        .modules
        .core
        .files
        .changes
        .copy_between(
            (source, ROOT_USER),
            "/source.txt",
            (destination, ROOT_USER),
            "/",
        )
        .await
        .unwrap();

    assert_eq!(result, Err(FileFailure::TooManyFiles));
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(destination, "/source.txt", false)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn should_require_an_execute_bit_for_root_and_for_traversal() {
    let (world, computer) = create_world_with_tree().await;
    let root_user = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, ROOT_USER)
        .await
        .unwrap()
        .unwrap();
    let test_user = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, "test")
        .await
        .unwrap()
        .unwrap();
    let mut notes = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/home/bob/notes.txt", false)
        .await
        .unwrap()
        .unwrap();

    notes.permissions = PermissionSet::parse("-rw-------").unwrap();
    assert!(!notes.can_execute(Some(&root_user)));
    notes.permissions = PermissionSet::parse("-rw------x").unwrap();
    assert!(notes.can_execute(Some(&root_user)));

    notes.permissions = PermissionSet::from_folder_flag(false);
    world
        .modules
        .core
        .files
        .changes
        .save_node(&notes)
        .await
        .unwrap();

    let mut bob = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", false)
        .await
        .unwrap()
        .unwrap();

    bob.permissions = PermissionSet::parse("drwx------").unwrap();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&bob)
        .await
        .unwrap();

    assert!(
        !world
            .modules
            .core
            .files
            .permissions
            .has_node_permission(&notes, Permission::Read, Some(&test_user))
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_entry_for_user(computer, "/home/bob/notes.txt", false, "test")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_entry_for_user(computer, "/home/bob/notes.txt", false, ROOT_USER)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_require_write_and_execute_to_modify_folder_contents() {
    let (world, computer) = create_world_with_tree().await;
    let account = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, "test")
        .await
        .unwrap()
        .unwrap();
    let mut home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/test", false)
        .await
        .unwrap()
        .unwrap();

    home_folder.permissions = PermissionSet::parse("drw--wx-wx").unwrap();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&home_folder)
        .await
        .unwrap();
    assert!(
        !world
            .modules
            .core
            .files
            .permissions
            .can_modify_contents(&home_folder, Some(&account))
            .await
            .unwrap()
    );

    home_folder.permissions = PermissionSet::parse("drwxrwxrwx").unwrap();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&home_folder)
        .await
        .unwrap();
    assert!(
        world
            .modules
            .core
            .files
            .permissions
            .can_modify_contents(&home_folder, Some(&account))
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_check_owner_and_group_changes_recursively() {
    let (world, computer) = create_world_with_tree().await;
    let account = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, "test")
        .await
        .unwrap()
        .unwrap();
    let guest = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, "guest")
        .await
        .unwrap()
        .unwrap();
    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/test", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .files
            .permissions
            .set_owner(&home_folder, Some(ROOT_USER), None, Some(&account), false)
            .await
            .unwrap(),
        Err(FileFailure::NoPermission)
    );
    assert_eq!(
        world
            .modules
            .core
            .files
            .permissions
            .set_owner(&home_folder, Some("test"), None, Some(&guest), false)
            .await
            .unwrap(),
        Err(FileFailure::NoPermission)
    );

    let child = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &home_folder,
            &NodeDraft::new_file(
                "root.txt",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_text("root"),
            ),
        )
        .await
        .unwrap();

    world
        .modules
        .core
        .files
        .permissions
        .set_owner(
            &home_folder,
            Some("test"),
            Some("test"),
            Some(&account),
            true,
        )
        .await
        .unwrap()
        .unwrap();

    let child = world
        .modules
        .core
        .files
        .lookup
        .find_node(computer, child.id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(child.owner, ROOT_USER);
}

#[tokio::test]
async fn should_merge_copies_and_preserve_destination_file_metadata() {
    let (world, computer) = create_world_with_tree().await;
    let account = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, ROOT_USER)
        .await
        .unwrap()
        .unwrap();
    let source = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", false)
        .await
        .unwrap()
        .unwrap();
    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .unwrap();

    let first_copy = world
        .modules
        .core
        .files
        .changes
        .copy_with_rules(
            &source,
            &root,
            "copy",
            Some(&account),
            Some(&account),
            false,
        )
        .await
        .unwrap()
        .unwrap();
    let extra = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &first_copy.node,
            &NodeDraft::new_file(
                "extra.txt",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_text("extra"),
            ),
        )
        .await
        .unwrap();
    let mut notes = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/copy/notes.txt", false)
        .await
        .unwrap()
        .unwrap();

    notes.owner = "test".to_owned();
    notes.group = "test".to_owned();
    notes.permissions = PermissionSet::parse("-rw-r--r--").unwrap();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&notes)
        .await
        .unwrap();

    let second_copy = world
        .modules
        .core
        .files
        .changes
        .copy_with_rules(
            &source,
            &root,
            "copy",
            Some(&account),
            Some(&account),
            false,
        )
        .await
        .unwrap()
        .unwrap();

    assert_eq!(second_copy.node.id, first_copy.node.id);
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_node(computer, extra.id)
            .await
            .unwrap()
            .is_some()
    );

    let notes = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/copy/notes.txt", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        (notes.owner.as_str(), notes.permissions.as_str()),
        ("test", "-rw-r--r--")
    );
}

#[tokio::test]
async fn should_skip_unreadable_copy_entries_and_reject_overwriting_oneself() {
    let (world, computer) = create_world_with_tree().await;
    let account = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, "test")
        .await
        .unwrap()
        .unwrap();
    let bob = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/bob", false)
        .await
        .unwrap()
        .unwrap();
    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/test", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &bob,
            &NodeDraft::new_file(
                "secret.txt",
                ROOT_USER,
                PermissionSet::parse("-rw-------").unwrap(),
                FileData::from_text("secret"),
            ),
        )
        .await
        .unwrap();

    let report = world
        .modules
        .core
        .files
        .changes
        .copy_with_rules(
            &bob,
            &home_folder,
            "filtered",
            Some(&account),
            Some(&account),
            false,
        )
        .await
        .unwrap()
        .unwrap();

    assert!(report.partial);
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/home/test/filtered/notes.txt", false)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/home/test/filtered/secret.txt", false)
            .await
            .unwrap()
            .is_none()
    );

    let notes = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/home/bob/notes.txt", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .files
            .changes
            .copy_with_rules(
                &notes,
                &bob,
                "notes.txt",
                Some(&account),
                Some(&account),
                false
            )
            .await
            .unwrap(),
        Err(FileFailure::OverwriteSelf)
    );
}

#[tokio::test]
async fn should_delete_depth_first_and_report_partial_or_cancelled_deletion() {
    let (world, computer) = create_world_with_tree().await;
    let account = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, "test")
        .await
        .unwrap()
        .unwrap();
    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/test", false)
        .await
        .unwrap()
        .unwrap();
    let top = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &home_folder,
            &NodeDraft::new_folder("top", "test", PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();
    let locked_folder = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &top,
            &NodeDraft::new_folder("locked", ROOT_USER, PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();
    let user_owned_file = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &top,
            &NodeDraft::new_file(
                "keep.txt",
                "test",
                PermissionSet::from_folder_flag(false),
                FileData::from_text("keep"),
            ),
        )
        .await
        .unwrap();
    let secret = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &locked_folder,
            &NodeDraft::new_file(
                "secret.txt",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_text("secret"),
            ),
        )
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .files
            .changes
            .delete_with_rules(&top, Some(&account))
            .await
            .unwrap(),
        Ok(true)
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_node(computer, user_owned_file.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_node(computer, secret.id)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_node(computer, top.id)
            .await
            .unwrap()
            .is_some()
    );

    assert_eq!(
        world
            .modules
            .core
            .files
            .changes
            .delete_with_rules(&locked_folder, Some(&account))
            .await
            .unwrap(),
        Err(FileFailure::DeletePermission(locked_folder.path.clone()))
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_node(computer, secret.id)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_timestamp_new_nodes_and_keep_timestamps_on_copies() {
    let (world, computer) = create_world_with_tree().await;
    let account = world
        .modules
        .core
        .computers
        .users
        .find_user(computer, ROOT_USER)
        .await
        .unwrap()
        .unwrap();

    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(root.permissions.as_str(), "drwxr-xr-x");
    assert!(root.timestamp < parse_date(greyhack_behaviour::START_DATE));
    world.modules.routines.set_date("05/Mar/2026 - 14:07");

    let home_folder = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home/test", false)
        .await
        .unwrap()
        .unwrap();
    let file = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &home_folder,
            &NodeDraft::new_file(
                "dated",
                "test",
                PermissionSet::from_folder_flag(false),
                FileData::from_text("date"),
            ),
        )
        .await
        .unwrap();

    assert_eq!(file.timestamp, parse_date("05/Mar/2026 - 14:07"));

    let copy = world
        .modules
        .core
        .files
        .changes
        .copy_with_rules(
            &file,
            &home_folder,
            "copy",
            Some(&account),
            Some(&account),
            false,
        )
        .await
        .unwrap()
        .unwrap();

    assert_eq!(copy.node.timestamp, file.timestamp);
}

#[tokio::test]
async fn should_transfer_ownership_and_preserve_metadata_on_scp_overwrite() {
    let (mut world, source, _) = create_computers_for_copy().await;
    let destination = world.handle.player();

    add_source_file(&mut world, source, FileData::from_text("scp")).await;

    let report = world
        .modules
        .core
        .files
        .changes
        .copy_between(
            (source, ROOT_USER),
            "/source.txt",
            (destination, "test"),
            "/home/test",
        )
        .await
        .unwrap()
        .unwrap();

    assert_eq!(report.node.owner, "test");

    let mut destination_node = report.node;

    destination_node.group = "custom".to_owned();
    destination_node.permissions = PermissionSet::parse("-rwxr-xr-x").unwrap();
    world
        .modules
        .core
        .files
        .changes
        .save_node(&destination_node)
        .await
        .unwrap();
    world
        .modules
        .core
        .files
        .changes
        .copy_between(
            (source, ROOT_USER),
            "/source.txt",
            (destination, "test"),
            "/home/test",
        )
        .await
        .unwrap()
        .unwrap();

    let copied_file = world
        .modules
        .core
        .files
        .lookup
        .find_file(destination, "/home/test/source.txt", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(copied_file.owner, "test");
    assert_eq!(copied_file.group, "custom");
    assert_eq!(copied_file.permissions.as_str(), "-rwxr-xr-x");
}

#[tokio::test]
async fn should_store_raw_commands_and_validate_the_apt_cache() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let computer = world.handle.player();
    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .unwrap();
    let binary = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &root,
            &NodeDraft::new_file(
                "record.bin",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_binary_size(42),
            ),
        )
        .await
        .unwrap();

    assert_eq!(binary.data().unwrap().command_name, "record.bin");
    world
        .modules
        .services
        .apt
        .update_apt_packages(computer, &[])
        .await
        .unwrap();
    assert_eq!(
        world
            .modules
            .services
            .apt
            .validate_apt_cache(computer)
            .await
            .unwrap(),
        Ok(())
    );

    let cache = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, "/etc/apt/aptcache.bin", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(cache.data().unwrap().command_name, "aptcache.bin");

    let apt = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/etc/apt", false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &apt,
            &NodeDraft::new_file(
                "aptcache.bin",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_text("not a cache"),
            ),
        )
        .await
        .unwrap();
    assert_eq!(
        world
            .modules
            .services
            .apt
            .validate_apt_cache(computer)
            .await
            .unwrap(),
        Err(AptFailure::InvalidCache)
    );
}
