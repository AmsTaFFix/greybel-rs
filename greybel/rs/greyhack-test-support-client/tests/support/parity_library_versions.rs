use greybel_test_support::future::block_on;
use greybel_test_support::interpreter::create_constant_clock_options;
use greyhack_behaviour::LibraryKind;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{LibraryReleaseReply, NetworkSnapshot};
use greyhack_world::World;

use super::intrinsics::{build_world_from_snapshot, run_many_with_world};
use super::mirror::parse_library;
use super::parity::{Outcome, build_outcomes_from_runs, collect_game_outcomes};

pub fn copy_with_libraries(
    user: &str,
    snapshot: &NetworkSnapshot,
    registered_libraries: &[&str],
) -> World {
    let world = build_world_from_snapshot(user, snapshot);

    for content in registered_libraries {
        block_on(
            world
                .modules
                .libraries
                .updates
                .register_library(&parse_library(content).expect("a library of the game")),
        )
        .expect("the game's library is registered");
    }

    world
}

async fn compare_runs(
    client: &TestClient,
    user: &str,
    scripts: &[String],
    build_world: impl Fn() -> World + Sync,
) -> Vec<Outcome> {
    let expected_outcomes = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
                let results = run_many_with_world(
                    &scripts,
                    user,
                    build_world(),
                    create_constant_clock_options,
                );

                build_outcomes_from_runs(&scripts, results)
            })
            .join()
            .expect("the intrinsics run")
    });
    let actual_outcomes = collect_game_outcomes(
        client,
        &scripts.iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .await;

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

pub async fn compare_with_libraries(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    registered_libraries: &[&str],
    scripts: &[String],
) -> Vec<Outcome> {
    compare_runs(client, user, scripts, || {
        copy_with_libraries(user, snapshot, registered_libraries)
    })
    .await
}

pub async fn compare_after_release(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    name: &str,
    scripts: &[String],
) -> (LibraryReleaseReply, Vec<Outcome>) {
    let release_reply = client
        .release_library_version(name)
        .await
        .expect("the game releases a version");
    let kind = LibraryKind::from_file_name(name).expect("a library of the game");
    let outcomes = compare_runs(client, user, scripts, || {
        let world = copy_with_libraries(
            user,
            snapshot,
            &[&release_reply.before, &release_reply.metaxploit_before],
        );

        block_on(
            world
                .modules
                .libraries
                .versions
                .release_library_version(kind),
        )
        .expect("the version is released")
        .expect("the library exists");

        world
    })
    .await;

    (release_reply, outcomes)
}

pub const BEFORE_SCRIPT: &str = "apt = include_lib(\"/lib/aptclient.so\"); mx = include_lib(\"/lib/metaxploit.so\"); pc = get_shell.host_computer; print apt.update; print pc.create_folder(home_dir, \"before\"); print apt.install(\"libssh.so\", home_dir + \"/before\"); print mx.load(home_dir + \"/before/libssh.so\").version; print apt.check_upgrade(home_dir + \"/before/libssh.so\")";

pub const AFTER_SCRIPT: &str = "apt = include_lib(\"/lib/aptclient.so\"); mx = include_lib(\"/lib/metaxploit.so\"); pc = get_shell.host_computer; print apt.update; print apt.check_upgrade(home_dir + \"/before/libssh.so\"); print pc.create_folder(home_dir, \"after\"); print apt.install(\"libssh.so\", home_dir + \"/after\"); print mx.load(home_dir + \"/after/libssh.so\").version; print apt.check_upgrade(home_dir + \"/after/libssh.so\")";
