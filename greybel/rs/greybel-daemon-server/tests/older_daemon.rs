use greybel_daemon_client::{
    ConnectFailure, DaemonClient, DaemonHostClient, DaemonToolchain, DaemonToolchainError,
    DaemonUpdate, UpdateObstacle,
};

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::older_daemon::OlderDaemon;

#[test]
fn should_name_the_version_of_a_daemon_with_an_older_duplex_core() {
    run_local(async {
        let daemon = OlderDaemon::start("older-version");

        for failure in [
            DaemonClient::connect(&daemon.access).await.err(),
            DaemonHostClient::connect(&daemon.access).await.err(),
        ] {
            assert!(
                matches!(
                    &failure,
                    Some(ConnectFailure::Incompatible(incompatibility))
                        if incompatibility.is_daemon_older()
                            && incompatibility.version.as_deref() == Some(OlderDaemon::VERSION)
                ),
                "{failure:?}"
            );
        }
    });
}

#[test]
fn should_update_a_daemon_with_an_older_duplex_core_and_stop_its_tasks_only_with_force() {
    run_local(async {
        let daemon = OlderDaemon::start("older-update");

        daemon.add_active_task();

        let failure = OlderDaemon::UPDATE
            .run(&daemon.access)
            .await
            .expect_err("a task runs");
        let previous = DaemonToolchain::find(&daemon.access).expect("the daemon still runs");
        let report = DaemonUpdate {
            force: true,
            ..OlderDaemon::UPDATE
        }
        .run(&daemon.access)
        .await
        .expect("updates the daemon");

        assert!(
            matches!(&failure, ConnectFailure::UpdateRefusal(refusal) if refusal.is_busy()),
            "{failure:?}"
        );
        assert_eq!(
            (
                report.previous_version.as_str(),
                report.result.version.as_str(),
                report.result.is_replacement,
            ),
            (OlderDaemon::VERSION, TestDaemon::VERSION, true)
        );
        assert_ne!(report.result.pid, previous.pid);

        daemon.stop_replacement().await;
    });
}

#[test]
fn should_connect_after_the_automatic_update_of_a_daemon_with_an_older_duplex_core() {
    run_local(async {
        let daemon = OlderDaemon::start("older-automatic-update");
        let command = daemon
            .create_command()
            .with_automatic_update(TestDaemon::VERSION);
        let client = DaemonClient::connect_or_start(&daemon.access, &command)
            .await
            .expect("connects to the new daemon");

        assert_eq!(client.info().version, TestDaemon::VERSION);

        daemon.stop_replacement().await;
    });
}

#[test]
fn should_stop_a_daemon_with_an_older_duplex_core() {
    run_local(async {
        let daemon = OlderDaemon::start("older-stop");

        assert!(
            DaemonHostClient::stop(&daemon.access)
                .await
                .expect("stops the daemon")
        );
        assert!(DaemonToolchain::find(&daemon.access).is_none());
    });
}

#[test]
fn should_name_the_process_of_a_daemon_whose_programs_are_missing() {
    run_local(async {
        let daemon = OlderDaemon::start("older-programs");
        let pid = DaemonToolchain::find(&daemon.access)
            .expect("the daemon runs")
            .pid;

        daemon.remove_programs();

        let failure = OlderDaemon::UPDATE
            .run(&daemon.access)
            .await
            .expect_err("no program can update the daemon");

        assert!(
            matches!(
                &failure,
                ConnectFailure::UpdateRefusal(refusal) if matches!(
                    &refusal.obstacle,
                    UpdateObstacle::Toolchain(DaemonToolchainError::Absence { pid: daemon_pid, .. })
                        if *daemon_pid == pid
                )
            ),
            "{failure:?}"
        );
    });
}
