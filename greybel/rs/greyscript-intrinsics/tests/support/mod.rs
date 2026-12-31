#![allow(dead_code)]

pub mod apt_repository;
pub mod bank_payments;
pub mod ctf_score;
pub mod debug;
pub mod economy;
pub mod exploit_shop;
pub mod filesystem;
pub mod game;
pub mod gui;
pub mod guilds;
pub mod library_versions;
pub mod mail;
pub mod network;
pub mod processes;
pub mod regex;
pub mod rshell;
pub mod safe_mode;
pub mod saved_networks;
pub mod scan;
pub mod scripts;
pub mod semantics;
pub mod smart;
pub mod sniffer;
pub mod system_log;
pub mod throttle;
pub mod traffic;

use greybel_test_support::future::block_on;
use greybel_test_support::world;
pub use greybel_test_support::world::{create_world_options, save_copy};
use greyhack_behaviour::{FileData, PermissionSet};
use greyhack_world::World;
use greyhack_world_core::{Computer, ComputerId, Router, RouterId};
use greyhack_world_libraries::{Library, NodeDraft};

pub fn read_computer(world: &World, id: ComputerId) -> Computer {
    block_on(world::read_computer(world, id))
}

pub fn read_router(world: &World, id: RouterId) -> Router {
    block_on(world::read_router(world, id))
}

pub fn read_routers(world: &World) -> Vec<Router> {
    block_on(world::read_routers(world))
}

pub fn copy(world: &mut World) -> World {
    let database = block_on(save_copy(world));

    block_on(World::load(&database)).expect("the world loads")
}

pub fn find_player_router(world: &World) -> RouterId {
    read_computer(world, world.handle.player())
        .router
        .expect("the player's network")
}

pub fn change_computer<T>(
    world: &mut World,
    id: ComputerId,
    change: impl FnOnce(&mut Computer) -> T,
) -> T {
    block_on(world::change_computer(world, id, change))
}

pub fn change_router<T>(
    world: &mut World,
    id: RouterId,
    change: impl FnOnce(&mut Router) -> T,
) -> T {
    block_on(world::change_router(world, id, change))
}

pub fn read_library(world: &World, computer: ComputerId, path: &str) -> Library {
    block_on(world::read_library(world, computer, path))
}

pub fn add_library(
    world: &mut World,
    computer: ComputerId,
    name: &str,
    data: FileData,
    library: Option<Library>,
) {
    block_on(async {
        let folder = world
            .modules
            .core
            .files
            .lookup
            .find_folder(computer, "/lib", true)
            .await
            .expect("the world reads")
            .expect("/lib");
        let mut node =
            NodeDraft::new_file(name, "root", PermissionSet::from_folder_flag(false), data);

        node.library = library.map(Box::new);
        world
            .modules
            .libraries
            .generator
            .add_full_node(&folder, &node)
            .await
            .expect("the world writes");
    });
}

pub fn set_library(world: &World, computer: ComputerId, path: &str, library: &Library) {
    block_on(async {
        let file = world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, path, true)
            .await
            .expect("the world reads")
            .expect("the file");

        world
            .modules
            .libraries
            .generator
            .set_full_library_of(&file, Some(library))
            .await
            .expect("the world writes");
    });
}
