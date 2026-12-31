use std::time::Instant;

use greybel_test_support::local::run_local;
use tokio::time::{sleep, timeout};

use crate::support::{
    EVENT_LIMIT, IDLE, connect, create_worlds_folder, run, start_shared_world, wait_for_shutdown,
};

#[test]
fn should_start_the_shared_server_once_and_share_its_world() {
    run_local(async {
        let world = start_shared_world(
            IDLE,
            &create_worlds_folder("should_start_the_shared_server_once_and_share_its_world"),
        )
        .await;
        let (writer, reader) = tokio::join!(connect(&world, "test"), connect(&world, "test"));
        let (writer, reader) = (
            writer.expect("the server starts"),
            reader.expect("the server is found"),
        );

        run(
            &writer,
            "computer = get_shell.host_computer\ncomputer.touch(home_dir, \"shared.txt\")\ncomputer.File(home_dir + \"/shared.txt\").set_content(\"from the writer\")",
        )
        .await;

        let read = run(
            &reader,
            "print get_shell.host_computer.File(home_dir + \"/shared.txt\").get_content",
        )
        .await;

        assert_eq!(read, "from the writer");
    });
}

#[test]
fn should_run_a_server_for_each_seed() {
    run_local(async {
        let world = start_shared_world(
            IDLE,
            &create_worlds_folder("should_run_a_server_for_each_seed"),
        )
        .await;
        let test = connect(&world, "test")
            .await
            .expect("the test server starts");
        let other = connect(&world, "other")
            .await
            .expect("the other server starts");

        run(
            &test,
            "get_shell.host_computer.touch(home_dir, \"test.txt\")",
        )
        .await;

        let visibility_output = run(
            &other,
            "print get_shell.host_computer.File(home_dir + \"/test.txt\") == null",
        )
        .await;
        let addresses = (
            world
                .resolve_endpoint("test")
                .await
                .expect("the test server runs"),
            world
                .resolve_endpoint("other")
                .await
                .expect("the other server runs"),
        );

        assert_eq!(visibility_output, "1");
        assert_ne!(addresses.0, addresses.1);
    });
}

#[test]
fn should_shut_down_only_after_the_idle_timeout_and_start_again_on_request() {
    run_local(async {
        let world = start_shared_world(
            IDLE,
            &create_worlds_folder(
                "should_shut_down_only_after_the_idle_timeout_and_start_again_on_request",
            ),
        )
        .await;
        let connection = connect(&world, "test").await.expect("the server runs");

        sleep(IDLE * 2).await;
        assert_eq!(
            run(&connection, "print 1").await,
            "1",
            "a connected server keeps running"
        );

        let release = Instant::now();

        drop(connection);
        timeout(EVENT_LIMIT, wait_for_shutdown(&world))
            .await
            .expect("the server shuts down when idle");
        assert!(
            release.elapsed() >= IDLE,
            "the server shuts down after {:?}, before the idle timeout",
            release.elapsed()
        );

        let again = connect(&world, "test")
            .await
            .expect("the server starts again");

        assert_eq!(run(&again, "print 2").await, "2");
    });
}

#[test]
fn should_interrupt_its_connections_and_generate_the_world_again_on_reset() {
    run_local(async {
        let world = start_shared_world(
            IDLE,
            &create_worlds_folder(
                "should_interrupt_its_connections_and_generate_the_world_again_on_reset",
            ),
        )
        .await;
        let before = connect(&world, "test").await.expect("the server starts");

        run(
            &before,
            "get_shell.host_computer.touch(home_dir, \"old.txt\")",
        )
        .await;

        world.reset("test").await.expect("the world resets");
        assert!(
            timeout(EVENT_LIMIT, before.wait_for_disconnect())
                .await
                .is_ok(),
            "the reset closes earlier connections"
        );

        let after = connect(&world, "test").await.expect("the server runs");

        assert_eq!(
            run(
                &after,
                "print get_shell.host_computer.File(home_dir + \"/old.txt\") == null"
            )
            .await,
            "1"
        );
    });
}
