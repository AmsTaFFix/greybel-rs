use greybel_daemon_client::{DaemonClient, DaemonHostClient, RequestFailure};
use greybel_daemon_server::protocol::admin::UpdateFailure;

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::stand_in::ProgramStandIn;

#[test]
fn should_refuse_an_update_while_a_task_runs_and_replace_the_daemon_with_force() {
    run_local(async {
        let store = TestDaemon::create_toolchain_store(
            "update",
            &["0.5.0", TestDaemon::VERSION],
            "task-reporter",
        );

        TestDaemon::add_example(&store, "0.5.0", "example-daemon", "greybel-daemon");
        TestDaemon::add_example(
            &store,
            TestDaemon::VERSION,
            "task-reporter",
            "task-reporter",
        );

        let daemon = TestDaemon::start_with_toolchains(None, Some(store)).await;
        let client = daemon.connect_client().await;
        let task = client
            .start_task(&TestDaemon::create_start_message(
                ProgramStandIn::TASK_REPORTER,
                &[],
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");

        TestDaemon::wait_for(&client, task.id, |task| task.state.is_some()).await;

        let host = DaemonHostClient::connect(&daemon.access)
            .await
            .expect("connects to the daemon host");
        let previous_info = host.description().clone();
        let busy_result = host.update(Some("0.5.0"), None, false).await;
        let update_result = host
            .update(Some("0.5.0"), None, true)
            .await
            .expect("updates the daemon");
        let replacement = DaemonHostClient::connect(&daemon.access)
            .await
            .expect("connects to the new daemon");

        assert!(
            matches!(
                &busy_result,
                Err(RequestFailure::Refusal(UpdateFailure::Busy { tasks }))
                    if tasks.len() == 1 && tasks[0].id == task.id
            ),
            "{busy_result:?}"
        );
        assert_eq!(
            (
                previous_info.tasks.len(),
                update_result.version.as_str(),
                update_result.is_replacement,
                replacement.description().pid,
            ),
            (1, "0.5.0", true, update_result.pid)
        );
        assert_ne!(update_result.pid, previous_info.pid);

        replacement.shutdown().await;
    });
}

#[test]
fn should_continue_when_the_new_daemon_does_not_start() {
    run_local(async {
        let store =
            TestDaemon::create_toolchain_store("failed-update", &["0.6.0"], "task-reporter");

        let daemon_file = store
            .folder()
            .join("0.6.0")
            .join(format!("greybel-daemon{}", std::env::consts::EXE_SUFFIX));

        std::fs::write(&daemon_file, "not a program").expect("writes the file");

        let daemon = TestDaemon::start_with_toolchains(None, Some(store)).await;
        let host = DaemonHostClient::connect(&daemon.access)
            .await
            .expect("connects to the daemon host");
        let failure = host.update(Some("0.6.0"), None, false).await;

        assert!(
            matches!(
                &failure,
                Err(RequestFailure::Refusal(UpdateFailure::Replacement { .. }))
            ),
            "{failure:?}"
        );
        assert!(DaemonClient::connect(&daemon.access).await.is_ok());
    });
}

#[test]
fn should_respond_without_a_replacement_at_the_same_version() {
    run_local(async {
        let store =
            TestDaemon::create_toolchain_store("current-update", &["0.0.1"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(store)).await;
        let host = DaemonHostClient::connect(&daemon.access)
            .await
            .expect("connects to the daemon host");
        let result = host
            .update(Some("0.0.1"), None, false)
            .await
            .expect("responds");

        assert_eq!(
            (result.version.as_str(), result.is_replacement),
            ("0.0.1", false)
        );
    });
}
