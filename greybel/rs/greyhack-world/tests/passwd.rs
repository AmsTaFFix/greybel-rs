use greyhack_behaviour::{PASSWD_PATH, PermissionSet};
use greyhack_world::World;
use greyhack_world_core::{ComputerId, User};
use greyhack_world_creation::NetworkOptions;

use crate::support::read_computers;
use crate::support::system_log::{FIRST_DATE, create_world_at};

#[tokio::test]
async fn should_set_root_and_etc_permissions_on_passwd_file_creation() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let files = &world.modules.core.files;
    let passwd = files
        .lookup
        .find_file(player, PASSWD_PATH, false)
        .await
        .unwrap()
        .unwrap();
    let root = files.lookup.find_root(player).await.unwrap().unwrap();
    let etc = files
        .lookup
        .find_folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();
    let owner_only = PermissionSet::parse("drwx------").unwrap();

    files.changes.remove_node(&passwd).await.unwrap();
    files
        .changes
        .set_permissions(&[&root, &etc], owner_only)
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .users
        .write_passwd(player, false)
        .await
        .unwrap();

    let root = files.lookup.find_root(player).await.unwrap().unwrap();
    let etc = files
        .lookup
        .find_folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(root.permissions.as_str(), "drwxr-xr-x");
    assert_eq!(etc.permissions.as_str(), "drwxr-xr-x");
}

#[tokio::test]
async fn should_preserve_folder_permissions_when_passwd_file_exists() {
    let world = create_world_at(FIRST_DATE).await;
    let player = world.handle.player();
    let files = &world.modules.core.files;
    let etc = files
        .lookup
        .find_folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();
    let owner_only = PermissionSet::parse("drwx------").unwrap();

    files
        .changes
        .set_permissions(&[&etc], owner_only)
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .users
        .write_passwd(player, false)
        .await
        .unwrap();

    let etc = files
        .lookup
        .find_folder(player, "/etc", false)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(etc.permissions.as_str(), "drwx------");
}

#[tokio::test]
async fn should_end_each_line_of_a_generated_passwd_file_with_a_line_break() {
    let world = create_world_at(FIRST_DATE).await;
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            computers: Some(1),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let player = world.handle.player();
    let mut computers: Vec<ComputerId> = read_computers(&world)
        .await
        .into_iter()
        .filter(|computer| computer.router == Some(router))
        .map(|computer| computer.id)
        .collect();

    computers.push(router.computer());

    for computer in computers {
        let users = world
            .modules
            .core
            .computers
            .list_users(computer)
            .await
            .unwrap();

        assert_eq!(
            read_passwd(&world, computer).await,
            format!("{}\n", User::format_passwd(&users))
        );
    }

    assert_eq!(
        read_passwd(&world, player).await,
        User::format_passwd(
            &world
                .modules
                .core
                .computers
                .list_users(player)
                .await
                .unwrap()
        )
    );
}

async fn read_passwd(world: &World, computer: ComputerId) -> String {
    world
        .modules
        .core
        .files
        .lookup
        .read_content(computer, PASSWD_PATH, false)
        .await
        .unwrap()
        .expect("a passwd file")
}
