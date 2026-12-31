use greyhack_behaviour::{FileData, PermissionSet, ROOT_USER};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::{ComputerId, NodeDraft};

use crate::support::factory_filesystem::{generate_world, npc};

pub async fn create_world_with_tree() -> (World, ComputerId) {
    let world = World::new(&PlayerOptions::default())
        .await
        .expect("the world generates");
    let computer = world.handle.player();
    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(computer)
        .await
        .unwrap()
        .expect("a root folder");
    let home = world
        .modules
        .core
        .files
        .lookup
        .find_folder(computer, "/home", true)
        .await
        .unwrap()
        .expect("/home");
    let user = world
        .modules
        .libraries
        .generator
        .add_full_node(
            &home,
            &NodeDraft::new_folder("bob", "bob", PermissionSet::from_folder_flag(true)),
        )
        .await
        .unwrap();

    world
        .modules
        .libraries
        .generator
        .add_full_node(
            &user,
            &NodeDraft::new_file(
                "notes.txt",
                "bob",
                PermissionSet::from_folder_flag(false),
                FileData::from_text("hi"),
            ),
        )
        .await
        .unwrap();

    let mut link = NodeDraft::new_folder("link", ROOT_USER, PermissionSet::from_folder_flag(true));

    "/home/bob".clone_into(&mut link.symlink);
    world
        .modules
        .libraries
        .generator
        .add_full_node(&root, &link)
        .await
        .unwrap();

    (world, computer)
}

pub async fn create_computers_for_copy() -> (World, ComputerId, ComputerId) {
    let world = generate_world().await;
    let source = world.handle.player();
    let destination = npc(&world).await.id;

    (world, source, destination)
}

pub async fn add_source_file(world: &mut World, computer: ComputerId, data: FileData) {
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
        .libraries
        .generator
        .add_full_node(
            &root,
            &NodeDraft::new_file(
                "source.txt",
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                data,
            ),
        )
        .await
        .unwrap();
}
