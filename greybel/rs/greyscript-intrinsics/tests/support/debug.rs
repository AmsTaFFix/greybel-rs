use greybel_test_support::future::block_on;
use greyhack_behaviour::{FileData, LibraryKind, PermissionSet};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_libraries::{Library, NodeDraft, NpcDebugCredentials, ZeroDayRumor};

use super::set_library;

pub fn create_debug_world() -> World {
    let world = block_on(World::new(&PlayerOptions::default())).expect("a world");

    block_on(
        world
            .modules
            .npcs
            .mail
            .add_mail_account("dbg@debug.local", "secret"),
    )
    .unwrap();
    block_on(
        world.modules.libraries.debug.restore_rumor(&ZeroDayRumor {
            npc_passwords: [(
                "dbg".to_owned(),
                NpcDebugCredentials {
                    password: "secret".to_owned(),
                    player_id: None,
                },
            )]
            .into_iter()
            .collect(),
            ..ZeroDayRumor::default()
        }),
    )
    .expect("the debug account is saved");

    let player = world.handle.player();

    set_library(
        &world,
        player,
        "/lib/metaxploit.so",
        &Library {
            kind: LibraryKind::Metaxploit,
            version: "1.0.0".to_owned(),
            zones: Vec::new(),
        },
    );

    block_on(async {
        let root = world
            .modules
            .core
            .files
            .lookup
            .find_folder(player, "/root", true)
            .await
            .expect("the world reads")
            .expect("/root");

        let challenge = world
            .modules
            .libraries
            .debug
            .debug_library(player, "/lib/metaxploit.so")
            .await
            .expect("the world reads")
            .expect("the debug library")
            .generate_challenge();

        world
            .modules
            .libraries
            .generator
            .add_full_node(
                &root,
                &NodeDraft::new_file(
                    "patch.src",
                    "test",
                    PermissionSet::from_folder_flag(false),
                    FileData::from_text(&challenge.correct_code),
                ),
            )
            .await
            .expect("the patch is added");
    });

    world
}
