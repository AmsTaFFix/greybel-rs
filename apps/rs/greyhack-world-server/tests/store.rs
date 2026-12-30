use std::process::Stdio;
use std::time::Duration;

use greybel_test_support::local::run_local;

use crate::support::store::{
    READ, WRITE, change_formats, list_databases, list_files_with_suffix, write_legacy_index,
};
use crate::support::{GameServerProcess, connect, create_worlds_folder, run, start_shared_world};

#[test]
fn should_keep_the_world_of_a_seed_for_the_next_server() {
    let folder = create_worlds_folder("keep");
    let arguments = [
        "--seed",
        "kept seed",
        "--worlds",
        folder.to_str().expect("a path"),
    ];
    let first = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        run(&first.connect().await, WRITE).await;
    });
    first.stop();

    let second = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        assert_eq!(run(&second.connect().await, READ).await, "1");
    });

    let index = std::fs::read_to_string(folder.join("worlds.json")).expect("the index is written");

    assert!(index.contains("\"kept seed\""), "{index}");
    assert_eq!(list_databases(&folder).len(), 1);
}

#[test]
fn should_open_a_saved_world_of_a_released_index() {
    let folder = create_worlds_folder("released index");
    let arguments = [
        "--seed",
        "released",
        "--worlds",
        folder.to_str().expect("a path"),
    ];
    let first = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        run(&first.connect().await, WRITE).await;
    });
    first.stop();
    write_legacy_index(&folder);

    let second = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        assert_eq!(run(&second.connect().await, READ).await, "1");
    });

    let index = std::fs::read_to_string(folder.join("worlds.json")).expect("the index is written");

    assert!(index.contains("\"format\""), "{index}");
    assert_eq!(list_databases(&folder).len(), 1);
}

#[test]
fn should_start_the_saved_world_over_on_reset() {
    let folder = create_worlds_folder("reset");

    run_local(async {
        let world = start_shared_world(Duration::from_secs(2), &folder).await;

        run(
            &connect(&world, "test").await.expect("the server starts"),
            WRITE,
        )
        .await;

        let before = list_databases(&folder);

        world.reset("test").await.expect("the world resets");

        assert_eq!(
            run(
                &connect(&world, "test").await.expect("the server runs"),
                READ
            )
            .await,
            "0"
        );

        let after = list_databases(&folder);

        assert_eq!(after.len(), 1, "{after:?}");
        assert_ne!(before, after, "the reset replaces the saved world");
    });
}

#[test]
fn should_keep_the_world_in_memory_while_another_server_uses_the_saved_one() {
    let folder = create_worlds_folder("busy");
    let arguments = ["--worlds", folder.to_str().expect("a path")];
    let first = GameServerProcess::start_with(&arguments, Stdio::inherit());
    let second = GameServerProcess::start_with(&arguments, Stdio::piped());

    run_local(async {
        assert_eq!(run(&second.connect().await, "print 1").await, "1");
    });

    let error = second.stop();

    assert!(
        error.contains("another world server uses the saved world"),
        "{error}"
    );
    drop(first);
}

#[test]
fn should_generate_a_world_again_whose_tables_changed_without_a_version_step() {
    let folder = create_worlds_folder("changed");
    let arguments = ["--worlds", folder.to_str().expect("a path")];
    let first = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        run(&first.connect().await, WRITE).await;
    });
    first.stop();
    change_formats(&folder, |format| format["schema"] = "0".into());

    let second = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        assert_eq!(run(&second.connect().await, READ).await, "0");
    });
    assert_eq!(list_files_with_suffix(&folder, ".db.outdated").len(), 1);
    assert_eq!(list_databases(&folder).len(), 1);
}

#[test]
fn should_retain_a_world_of_a_newer_version_and_run_in_memory() {
    let folder = create_worlds_folder("newer");
    let arguments = ["--worlds", folder.to_str().expect("a path")];
    let first = GameServerProcess::start_with(&arguments, Stdio::inherit());

    run_local(async {
        run(&first.connect().await, WRITE).await;
    });
    first.stop();

    let saved_databases = list_databases(&folder);

    change_formats(&folder, |format| {
        for version in format["versions"]
            .as_object_mut()
            .expect("versions")
            .values_mut()
        {
            *version = 999.into();
        }
    });

    let second = GameServerProcess::start_with(&arguments, Stdio::piped());

    run_local(async {
        assert_eq!(run(&second.connect().await, READ).await, "0");
    });

    let error = second.stop();

    assert!(error.contains("from a newer Greybel version"), "{error}");
    assert_eq!(list_databases(&folder), saved_databases);
    assert!(list_files_with_suffix(&folder, ".outdated").is_empty());
}
