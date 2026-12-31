use std::process::{Command, Stdio};
use std::time::Duration;

use greybel_runtime_client::WorldServiceFailure;
use greybel_test_support::local::run_local;

use crate::support::{GameServerProcess, create_worlds_folder, start_shared_world};

#[test]
fn should_list_and_delete_saved_worlds_through_the_world_store() {
    let folder = create_worlds_folder("admin");
    let folder_text = folder.to_str().expect("a path").to_owned();

    run_local(async move {
        let world = start_shared_world(Duration::from_secs(2), &folder).await;
        let server = GameServerProcess::start_with(
            &["--seed", "admin", "--worlds", &folder_text],
            Stdio::inherit(),
        );
        let descriptions = world.list().await.expect("lists the saved worlds");

        assert_eq!(
            descriptions
                .iter()
                .map(|description| (
                    description.world.seed.as_str(),
                    description.world.is_readable
                ))
                .collect::<Vec<_>>(),
            [("admin", true)]
        );

        let busy = world.delete("admin", false).await;

        assert!(
            matches!(&busy, Err(WorldServiceFailure::Busy { seed }) if seed == "admin"),
            "{busy:?}"
        );
        drop(server);

        let entry = world
            .delete("admin", false)
            .await
            .expect("deletes the world");
        let absent = world.delete("admin", false).await;

        assert_eq!(entry.seed, "admin");
        assert!(
            matches!(&absent, Err(WorldServiceFailure::Absent { seed }) if seed == "admin"),
            "{absent:?}"
        );
        assert!(
            world
                .list()
                .await
                .expect("lists the saved worlds")
                .is_empty()
        );
    });
}

#[test]
fn should_refuse_to_serve_the_world_store_without_the_daemon() {
    let output = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
        .arg("store")
        .env_remove("GREYBEL_TASK")
        .output()
        .expect("the store command runs");

    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("only as a task of the daemon"),
        "{output:?}"
    );
}
