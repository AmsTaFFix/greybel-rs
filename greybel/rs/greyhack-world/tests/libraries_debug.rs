use greyhack_behaviour::{GUEST_USER, MAX_DEBUG_LOGIN_ATTEMPTS, ROOT_USER};
use greyhack_world_libraries::{DebugFailure, DebugLibraryPatch, DebugPayload, PartialObject};

use crate::support::debug::{LIBRARY_PATH, create_debug_world};

#[tokio::test]
async fn should_block_debug_login_after_the_attempt_limit() {
    let (world, _) = create_debug_world().await;
    let debug = &world.modules.libraries.debug;
    let player = debug.player_id();

    for attempt in 1..=MAX_DEBUG_LOGIN_ATTEMPTS {
        assert_eq!(
            debug
                .login_debug_for_player(&player, "dbg", "wrong")
                .await
                .unwrap(),
            Err(DebugFailure::IncorrectPassword)
        );
        assert_eq!(
            debug.rumor().await.unwrap().players[&player].login_attempts,
            attempt
        );
    }

    assert_eq!(
        debug
            .login_debug_for_player(&player, "dbg", "secret")
            .await
            .unwrap(),
        Err(DebugFailure::LoginLockout)
    );
    assert_eq!(
        debug.rumor().await.unwrap().players[&player].login_attempts,
        MAX_DEBUG_LOGIN_ATTEMPTS
    );

    let mut rumor = debug.rumor().await.unwrap();

    rumor.players.get_mut(&player).unwrap().login_attempts = 1;
    debug.restore_rumor(&rumor).await.unwrap();
    assert_eq!(
        debug
            .login_debug_for_player(&player, "dbg", "secret")
            .await
            .unwrap(),
        Ok(())
    );
    // Grey Hack retains the login failure count until a new rumor, unlike the old sandbox table.
    assert_eq!(
        debug.rumor().await.unwrap().players[&player].login_attempts,
        1
    );
    assert_eq!(
        debug.rumor().await.unwrap().npc_passwords["dbg"].player_id,
        Some(player)
    );
}

#[tokio::test]
async fn should_scan_and_patch_a_debug_library() {
    let (world, computer) = create_debug_world().await;

    let expected_challenge = world
        .modules
        .libraries
        .debug
        .debug_library(computer, LIBRARY_PATH)
        .await
        .unwrap()
        .unwrap()
        .generate_challenge();

    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .scan_debug_library(computer, LIBRARY_PATH)
            .await
            .unwrap(),
        Ok(expected_challenge)
    );
    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .debug_library_patch(computer, LIBRARY_PATH, true)
            .await
            .unwrap(),
        DebugLibraryPatch::NoPatch
    );
    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .patch_debug_library(computer, LIBRARY_PATH, "/root/patch.src")
            .await
            .unwrap(),
        Ok(())
    );
    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .debug_library_patch(computer, LIBRARY_PATH, false)
            .await
            .unwrap(),
        DebugLibraryPatch::PatchPresent
    );
    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .scan_debug_library(computer, LIBRARY_PATH)
            .await
            .unwrap(),
        Err(DebugFailure::ScanPatchPresent)
    );
}

#[tokio::test]
async fn should_lock_debug_tests_after_an_incorrect_answer() {
    let (world, computer) = create_debug_world().await;

    let error_lines = world
        .modules
        .libraries
        .debug
        .debug_library(computer, LIBRARY_PATH)
        .await
        .unwrap()
        .unwrap()
        .generate_challenge()
        .error_lines;
    let mut duplicated_lines = error_lines.clone();

    duplicated_lines.push(error_lines[0]);

    let found_zero_day = world
        .modules
        .libraries
        .debug
        .run_debug_library_tests(computer, LIBRARY_PATH, "dbg", &duplicated_lines)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        found_zero_day,
        world
            .modules
            .libraries
            .debug
            .debug_library(computer, LIBRARY_PATH)
            .await
            .unwrap()
            .unwrap()
            .generate_zero_day()
    );

    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .run_debug_library_tests(computer, LIBRARY_PATH, "dbg", &[])
            .await
            .unwrap(),
        Err(DebugFailure::IncorrectErrorLines)
    );
    assert!(
        world.modules.libraries.debug.rumor().await.unwrap().players["dbg"].failed_unit_testing
    );
    assert_eq!(
        world
            .modules
            .libraries
            .debug
            .run_debug_library_tests(computer, LIBRARY_PATH, "dbg", &[1])
            .await
            .unwrap(),
        Err(DebugFailure::UnitTestLockout)
    );
}

#[tokio::test]
async fn should_return_partial_objects_and_reset_only_the_automatic_patch_schedule() {
    let (world, computer) = create_debug_world().await;
    let library = world
        .modules
        .libraries
        .debug
        .debug_library(computer, LIBRARY_PATH)
        .await
        .unwrap()
        .unwrap();
    let zero_day = library.generate_zero_day();
    let mut patch_state = library.clone();

    patch_state.patch_seed = Some(library.seed - 1);
    patch_state.auto_patch_at = Some(world.handle.time_seconds());
    patch_state.num_patches = 1;
    world
        .modules
        .libraries
        .debug
        .save_debug_library(&patch_state)
        .await
        .unwrap();

    let node = world
        .modules
        .core
        .files
        .lookup
        .find_file(computer, LIBRARY_PATH, false)
        .await
        .unwrap()
        .unwrap();
    let normal_user = world
        .modules
        .core
        .computers
        .users
        .find_normal_user(computer)
        .await
        .unwrap()
        .unwrap_or_else(|| ROOT_USER.to_owned());
    let resolve_expected_user = |choice: &str| {
        if choice == ROOT_USER || choice == GUEST_USER {
            choice.to_owned()
        } else {
            normal_user.clone()
        }
    };

    let payload = world
        .modules
        .libraries
        .debug
        .create_debug_library_payload(computer, LIBRARY_PATH, &zero_day.address, "")
        .await
        .unwrap();
    let DebugPayload::Objects(objects) = payload else {
        panic!("the payload returns objects");
    };

    assert_eq!(objects.len(), 3);
    assert_eq!(
        objects[0],
        PartialObject::Computer {
            computer,
            user: resolve_expected_user(&zero_day.objects[0].access),
            methods: zero_day.objects[0].methods.clone(),
        }
    );
    assert_eq!(
        objects[1],
        PartialObject::File {
            computer,
            node: node.id,
            path: LIBRARY_PATH.to_owned(),
            user: resolve_expected_user(&zero_day.objects[1].access),
            methods: zero_day.objects[1].methods.clone(),
        }
    );
    assert!(matches!(objects[2], PartialObject::Library { .. }));

    let library = world
        .modules
        .libraries
        .debug
        .debug_library(computer, LIBRARY_PATH)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(library.patch_seed, Some(library.seed - 1));
    assert_eq!(library.auto_patch_at, None);
    assert_eq!(library.num_patches, 0);
}
