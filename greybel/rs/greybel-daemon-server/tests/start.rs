use std::sync::{Arc, Barrier};
use std::time::Duration;

use greybel_daemon_client::{ConnectFailure, DaemonClient, DaemonHostClient};
use greybel_daemon_server::{DaemonAccess, DaemonRun};
use greybel_test_support::TempFolder;
use greybel_test_support::port::PortProbe;

use crate::support::daemon::{TestDaemon, run_local};

const CLIENT_COUNT: usize = 6;

struct StartFixture {
    folder: TempFolder,
    access: DaemonAccess,
}

impl StartFixture {
    fn new(name: &str) -> Self {
        let folder = TempFolder::new(name, std::iter::empty::<(&str, &str)>());
        let port = PortProbe::find();
        let access = DaemonAccess {
            port,
            token_file: folder.path().join(format!("{port}.token")),
        };

        Self { folder, access }
    }

    fn spawn_log(&self) -> std::path::PathBuf {
        self.folder.path().join("spawns")
    }

    fn stop(&self) {
        let _ = run_local(DaemonHostClient::stop(&self.access));
    }
}

#[test]
fn should_start_one_daemon_for_threads_that_start_it_at_once() {
    let fixture = StartFixture::new("greybel-thread-start");
    let barrier = Arc::new(Barrier::new(CLIENT_COUNT));
    let threads: Vec<_> = (0..CLIENT_COUNT)
        .map(|_| {
            let access = fixture.access.clone();
            let command =
                TestDaemon::create_spawn_log_command(&fixture.spawn_log(), Duration::from_secs(5));
            let barrier = Arc::clone(&barrier);

            std::thread::spawn(move || {
                barrier.wait();

                run_local(async {
                    DaemonClient::connect_or_start(&access, &command)
                        .await
                        .map(|client| client.info().pid)
                        .map_err(|failure| failure.to_string())
                })
            })
        })
        .collect();
    let pids: Vec<_> = threads
        .into_iter()
        .map(|thread| thread.join().expect("the client ends"))
        .collect();
    let spawn_count = TestDaemon::count_spawns(&fixture.spawn_log());

    fixture.stop();

    assert_eq!(
        (
            spawn_count,
            pids.iter().all(|pid| pids.first() == Some(pid))
        ),
        (1, true),
        "{pids:?}"
    );
}

#[test]
fn should_start_one_daemon_for_processes_that_start_it_at_once() {
    let fixture = StartFixture::new("greybel-process-start");
    let starts: Vec<_> = (0..CLIENT_COUNT)
        .map(|_| {
            TestDaemon::create_start_command(&fixture.access, &fixture.spawn_log())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("the start command runs")
        })
        .collect();
    let outputs: Vec<_> = starts
        .into_iter()
        .map(|start| start.wait_with_output().expect("the start command ends"))
        .collect();
    let spawn_count = TestDaemon::count_spawns(&fixture.spawn_log());
    let start_count = outputs
        .iter()
        .filter(|output| String::from_utf8_lossy(&output.stdout).contains("started"))
        .count();

    fixture.stop();

    assert_eq!(
        (
            spawn_count,
            start_count,
            outputs.iter().all(|output| output.status.success())
        ),
        (1, 1, true),
        "{outputs:?}"
    );
}

#[test]
fn should_report_the_running_daemon_from_the_start_command() {
    let fixture = StartFixture::new("greybel-start-command");
    let first = TestDaemon::create_start_command(&fixture.access, &fixture.spawn_log())
        .output()
        .expect("the start command runs");
    let second = TestDaemon::create_start_command(&fixture.access, &fixture.spawn_log())
        .output()
        .expect("the start command runs");
    let pid = DaemonRun::find(&fixture.access.run_lock())
        .expect("reads the run lock")
        .map(|run| run.pid);

    fixture.stop();

    let pid = pid.expect("the daemon has the run lock");
    let port = fixture.access.port;

    assert_eq!(
        (
            String::from_utf8_lossy(&first.stdout).trim(),
            String::from_utf8_lossy(&second.stdout).trim(),
            TestDaemon::count_spawns(&fixture.spawn_log()),
        ),
        (
            format!("The daemon on port {port} started (process {pid}).").as_str(),
            format!("The daemon on port {port} runs (process {pid}).").as_str(),
            1
        )
    );
}

#[test]
fn should_stop_a_started_daemon_that_doesnt_respond_from_the_start_command() {
    let fixture = StartFixture::new("greybel-unresponsive-start-command");
    let output = TestDaemon::create_start_command(&fixture.access, &fixture.spawn_log())
        .env("GREYBEL_TEST_DAEMON_BLOCK", "start")
        .output()
        .expect("the start command runs");
    let message = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        (
            output.status.success(),
            DaemonRun::find(&fixture.access.run_lock()).expect("reads the run lock"),
        ),
        (false, None)
    );
    assert!(
        message.starts_with(&format!(
            "the daemon couldn't start: {} didn't respond within 30 s and was stopped; see ",
            TestDaemon::example_program().display()
        )),
        "{message}"
    );
}

#[test]
fn should_start_a_daemon_after_the_previous_one_was_killed() {
    let fixture = StartFixture::new("greybel-killed-daemon");
    let command =
        TestDaemon::create_spawn_log_command(&fixture.spawn_log(), Duration::from_secs(5));
    let (first, second) = run_local(async {
        let first = DaemonClient::connect_or_start(&fixture.access, &command)
            .await
            .expect("starts the daemon")
            .info()
            .pid;

        DaemonRun::kill(&fixture.access.run_lock(), first).expect("kills the daemon");

        let second = DaemonClient::connect_or_start(&fixture.access, &command)
            .await
            .expect("starts another daemon")
            .info()
            .pid;

        (first, second)
    });

    fixture.stop();

    assert_ne!(first, second);
    assert_eq!(TestDaemon::count_spawns(&fixture.spawn_log()), 2);
}

#[test]
fn should_report_a_daemon_that_stopped_responding_instead_of_starting_another() {
    let fixture = StartFixture::new("greybel-stuck-daemon");
    let mut daemon = TestDaemon::start_process_at_stage(&fixture.access, "loop");
    let command =
        TestDaemon::create_spawn_log_command(&fixture.spawn_log(), Duration::from_secs(5));
    let failure = run_local(DaemonClient::connect_or_start(&fixture.access, &command))
        .err()
        .expect("the daemon doesn't respond");
    let is_killed =
        DaemonRun::kill(&fixture.access.run_lock(), daemon.id()).expect("kills the daemon");

    let _ = daemon.wait();

    assert!(
        matches!(failure, ConnectFailure::Stuck { pid, .. } if pid == daemon.id()),
        "{failure}"
    );
    assert_eq!(
        (
            failure.to_string(),
            TestDaemon::count_spawns(&fixture.spawn_log()),
            is_killed
        ),
        (
            format!(
                "greybel-daemon (PID {}) on port {} stopped responding; the doctor's stop-daemon fix stops it",
                daemon.id(),
                fixture.access.port
            ),
            0,
            true
        )
    );
}

#[test]
fn should_report_a_daemon_that_doesnt_accept_connections_instead_of_starting_another() {
    let fixture = StartFixture::new("greybel-closed-daemon");
    let mut daemon = TestDaemon::start_process_at_stage(&fixture.access, "start");
    let command =
        TestDaemon::create_spawn_log_command(&fixture.spawn_log(), Duration::from_secs(5));
    let failure = run_local(DaemonClient::connect_or_start(&fixture.access, &command))
        .err()
        .expect("the daemon doesn't accept connections");

    let _ = daemon.kill();
    let _ = daemon.wait();

    assert_eq!(
        (
            failure.to_string(),
            TestDaemon::count_spawns(&fixture.spawn_log())
        ),
        (
            format!(
                "greybel-daemon (PID {}) runs but doesn't accept connections on port {}; the doctor's stop-daemon fix \
                 stops it",
                daemon.id(),
                fixture.access.port
            ),
            0
        )
    );
}
