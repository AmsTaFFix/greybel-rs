use greybel_test_support::future::block_on;
use greyhack_behaviour::Requirement;
use greyhack_world::World;
use greyhack_world_libraries::ZeroDayPlayerState;

use crate::support::debug::create_debug_world;
use crate::support::save_copy;
use crate::support::scripts::run_on_host;

#[test]
fn should_run_unit_testing_and_lock_out_a_failed_attempt() {
    let world = create_debug_world();

    let code = r#"
meta = include_lib("/lib/metaxploit.so")
lib = meta.load("/lib/metaxploit.so")
debug = lib.debug_tools("dbg", "secret")
print debug.unit_testing([999999])
print debug.unit_testing([1])
"#;

    let (output, error, restored_world) = run_on_host(code, world, true);

    assert_eq!(error, None);
    assert!(
        output.contains("Suspicious activity on the API. Access blocked."),
        "{output}"
    );
    assert!(
        output.contains("Error: Previous unit test failed. Access denied."),
        "{output}"
    );
    assert!(
        block_on(restored_world.modules.libraries.debug.rumor())
            .unwrap()
            .players
            .values()
            .any(|player| player.failed_unit_testing)
    );
}

#[test]
fn should_report_a_zero_day_and_create_partial_payload_objects() {
    let world = create_debug_world();

    let address = block_on(
        world
            .modules
            .libraries
            .debug
            .debug_library(world.handle.player(), "/lib/metaxploit.so"),
    )
    .unwrap()
    .unwrap()
    .generate_zero_day()
    .address;
    let mut library = block_on(
        world
            .modules
            .libraries
            .debug
            .debug_library(world.handle.player(), "/lib/metaxploit.so"),
    )
    .unwrap()
    .unwrap();

    library.patch_seed = Some(library.seed - 1);
    block_on(world.modules.libraries.debug.save_debug_library(&library)).unwrap();

    let lines = format!("{:?}", library.generate_challenge().error_lines);

    let code = format!(
        r#"
meta = include_lib("/lib/metaxploit.so")
lib = meta.load("/lib/metaxploit.so")
debug = lib.debug_tools("dbg", "secret")
print debug.unit_testing({lines})
objects = debug.payload("{address}")
print len(objects)
print objects[0]["classID"]
print objects[1]["classID"]
print objects[2]["classID"]
"#
    );

    let (output, error, restored_world) = run_on_host(&code, world, true);

    assert_eq!(error, None);
    assert!(
        output.contains("Starting testing in selected lines"),
        "{output}"
    );
    assert!(
        output.contains("A potential issue has been found"),
        "{output}"
    );
    assert!(output.contains("New vulnerability found"), "{output}");
    assert!(output.ends_with("3\npcomputer\npfile\nMetaLib"), "{output}");
    assert!(
        !block_on(
            restored_world
                .modules
                .libraries
                .debug
                .debug_library(restored_world.player(), "/lib/metaxploit.so")
        )
        .unwrap()
        .unwrap()
        .is_patched(restored_world.time_seconds())
    );
}

#[test]
fn should_reject_payload_for_an_unknown_memory_zone() {
    let world = create_debug_world();
    let code = r#"
meta = include_lib("/lib/metaxploit.so")
lib = meta.load("/lib/metaxploit.so")
debug = lib.debug_tools("dbg", "secret")
print debug.payload("0xBAD")
"#;

    let (output, error, _) = run_on_host(code, world, true);

    assert_eq!(error, None);
    assert_eq!(
        output,
        "Failed: No vulnerabilities have been found in the specified memory area."
    );
}

#[tokio::test]
async fn should_preserve_the_unit_test_lockout() {
    let mut world = create_debug_world();

    let debug = &world.modules.libraries.debug;
    let mut rumor = debug.rumor().await.unwrap();

    rumor.players.insert(
        debug.player_id(),
        ZeroDayPlayerState {
            failed_unit_testing: true,
            ..ZeroDayPlayerState::default()
        },
    );
    debug.restore_rumor(&rumor).await.unwrap();

    let database = save_copy(&mut world).await;

    let restored_world = World::load(&database).await.unwrap();

    assert!(
        restored_world
            .modules
            .libraries
            .debug
            .rumor()
            .await
            .unwrap()
            .players
            .values()
            .any(|player| player.failed_unit_testing)
    );
}

#[test]
fn should_generate_nonremote_zero_day_requirements_deterministically() {
    let world = create_debug_world();
    let library = block_on(
        world
            .modules
            .libraries
            .debug
            .debug_library(world.handle.player(), "/lib/metaxploit.so"),
    )
    .unwrap()
    .unwrap();
    let first = library.generate_zero_day();
    let second = library.generate_zero_day();

    assert_eq!(first, second);
    assert_eq!(first.vulnerability.requirements.len(), 3);
    for requirement in [
        Requirement::Library,
        Requirement::NumberUsersRegister,
        Requirement::PathExist,
    ] {
        assert!(first.vulnerability.requirements.contains(&requirement));
    }

    assert!(
        !first
            .vulnerability
            .requirements
            .contains(&Requirement::LocalNetwork)
    );
    assert_eq!(first.vulnerability.user, "guest");
}
