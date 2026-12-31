//! A quarantined program that isn't notarized opens Gatekeeper's dialog, so these tests only inspect its download mark
//! or terminate it after it starts.

use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

use greybel_daemon_client::{ConnectFailure, DaemonClient, DaemonCommand};
use greybel_daemon_server::protocol::client::TaskEnd;
use greybel_daemon_server::{BlockCause, DaemonAccess, ProgramBlock};
use greybel_test_support::TempFolder;
use greybel_test_support::port::PortProbe;

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::stand_in::ProgramStandIn;

const SIGKILL: i32 = 9;

fn copy_example(folder: &TempFolder, example: &str, name: &str) -> PathBuf {
    let program = folder.path().join(name);

    std::fs::copy(TestDaemon::examples_folder().join(example), &program)
        .expect("copies the example");

    program
}

fn quarantine(program: &Path) {
    let status = std::process::Command::new("xattr")
        .args(["-w", "com.apple.quarantine", "0081;6b16ae3c;Safari;"])
        .arg(program)
        .status()
        .expect("runs xattr");

    assert!(status.success());
}

#[test]
fn should_explain_gatekeeper_for_a_quarantined_program() {
    let folder = TempFolder::new("greybel-block", std::iter::empty::<(&str, &str)>());
    let program = copy_example(&folder, "task-reporter", "greybel-daemon");
    let kill = ExitStatus::from_raw(SIGKILL);

    assert_eq!(
        ProgramBlock::from_exit(&program, kill, Duration::from_secs(1)),
        None
    );
    assert_eq!(
        ProgramBlock::from_unresponsiveness(&program, Duration::from_secs(10)),
        None
    );

    quarantine(&program);

    let block = ProgramBlock::from_exit(&program, kill, Duration::from_secs(3))
        .expect("Gatekeeper ended the program");

    assert_eq!(block.cause(), BlockCause::Gatekeeper);
    assert_eq!(
        block.to_string(),
        format!(
            "macOS blocked greybel-daemon because it was downloaded from the internet and isn't notarized. Allow it \
             under System Settings › Privacy & Security, or remove the download mark: xattr -dr \
             com.apple.quarantine \"{}\" (signal: 9 (SIGKILL))",
            folder.path().display()
        )
    );
    assert!(ProgramBlock::from_unresponsiveness(&program, Duration::from_secs(10)).is_some());
    assert!(
        ProgramBlock::from_spawn_error(&program, &std::io::Error::from_raw_os_error(1)).is_some()
    );
    assert_eq!(
        ProgramBlock::from_spawn_error(&program, &std::io::Error::from_raw_os_error(2)),
        None
    );
}

#[test]
fn should_end_a_task_with_the_explanation_when_gatekeeper_kills_it() {
    run_local(async {
        let store = TestDaemon::create_toolchain_store(
            "block-task",
            &[TestDaemon::VERSION],
            "task-reporter",
        );
        let program = store.folder().join(TestDaemon::VERSION).join(
            ProgramStandIn::platform_executable_name(ProgramStandIn::TASK_REPORTER),
        );
        let daemon = TestDaemon::start_with_toolchains(None, Some(store)).await;
        let client = daemon.connect_client().await;
        let start =
            TestDaemon::create_start_message(ProgramStandIn::TASK_REPORTER, &[], Vec::new(), true);

        let task = client.start_task(&start).await.expect("starts the task");
        let active_task = TestDaemon::wait_for(&client, task.id, |task| !task.log.is_empty()).await;
        let pid = active_task.pid.expect("the task runs");

        quarantine(&program);
        assert!(
            std::process::Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .status()
                .expect("runs kill")
                .success()
        );

        let task_with_end = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert!(
            matches!(
                &task_with_end.end,
                Some(TaskEnd::Failure { message })
                    if message.starts_with("macOS blocked greybel-runtime because it was downloaded")
            ),
            "{:?}",
            task_with_end.end
        );
    });
}

#[test]
fn should_explain_gatekeeper_when_it_kills_the_daemon_while_starting() {
    use std::os::unix::fs::PermissionsExt as _;

    run_local(async {
        // Avoid running a quarantined file.
        let folder = TempFolder::new(
            "greybel-block-daemon",
            [(
                "greybel-daemon",
                "#!/bin/sh\nxattr -w com.apple.quarantine '0081;6b16ae3c;Safari;' \"$0\"\nkill -KILL $$\n",
            )],
        );
        let program = folder.path().join("greybel-daemon");

        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
            .expect("makes the script executable");

        let access = DaemonAccess {
            port: PortProbe::find(),
            token_file: folder.path().join("daemon.token"),
        };
        let command = DaemonCommand::new(&program, Vec::<String>::new(), Duration::ZERO);
        let failure = DaemonClient::connect_or_start(&access, &command)
            .await
            .err()
            .expect("the daemon doesn't start");

        assert!(
            matches!(
                &failure,
                ConnectFailure::Block(block) if block.cause() == BlockCause::Gatekeeper
            ),
            "{failure}"
        );
        assert!(
            failure
                .to_string()
                .starts_with("the daemon couldn't start: macOS blocked greybel-daemon because"),
            "{failure}"
        );
    });
}
