use std::process::Command;

use greybel_daemon_client::RequestFailure;
use greybel_daemon_server::protocol::client::{
    StartFailure, TaskEnd, ToolchainFailure, ToolchainLookupFailure,
};

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::feed::FeedServer;
use crate::support::stand_in::ProgramStandIn;
use crate::support::toolchain::create_toolchain_request;

#[test]
fn should_start_a_program_from_an_installed_version_that_meets_the_requirement() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("requirement", &["0.4.1", "0.5.0"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message(ProgramStandIn::TASK_REPORTER, &[], Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.4.0", Some("^0.4")));

        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");

        TestDaemon::wait_for(&client, task.id, |task| task.state.is_some()).await;
        client.stop_task(task.id).await.expect("stops the task");

        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(
            (task.toolchain_version.as_deref(), ended_task.end),
            (
                Some("0.4.1"),
                Some(TaskEnd::Termination {
                    reason: "it was stopped".to_owned(),
                })
            )
        );
    });
}

#[test]
fn should_return_the_folder_of_an_installed_version() {
    run_local(async {
        let toolchains = TestDaemon::create_toolchain_store("path", &["0.4.1"], "task-reporter");
        let folder = toolchains.folder().to_owned();
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let toolchain = client
            .provide_toolchain(&create_toolchain_request("0.4.1", None))
            .await
            .expect("finds the version");
        let available_toolchains = client.list_toolchains().await.expect("lists the versions");

        assert_eq!(
            (
                toolchain.version.as_str(),
                std::path::PathBuf::from(&toolchain.folder),
                available_toolchains.len()
            ),
            ("0.4.1", folder.join("0.4.1"), 1)
        );
    });
}

#[test]
fn should_refuse_a_version_it_can_neither_find_nor_install() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("unavailable", &["0.4.1"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message(ProgramStandIn::TASK_REPORTER, &[], Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.3.0", Some("^0.3")));

        let refusal = client.start_task(&start_message).await;

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(StartFailure::Toolchain { .. }))
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_refuse_a_toolchain_without_a_store() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let refusal = client
            .provide_toolchain(&create_toolchain_request("0.4.1", None))
            .await;

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(
                    ToolchainLookupFailure::Toolchain { .. }
                ))
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_remove_only_a_version_no_running_task_uses() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("removal", &["0.4.1", "0.5.0"], "task-reporter");
        let folder = toolchains.folder().to_owned();
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message(ProgramStandIn::TASK_REPORTER, &[], Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.4.1", None));

        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");
        let refusal = client.remove_toolchain("0.4.1").await;
        let removal = client.remove_toolchain("0.5.0").await;
        let absent_result = client.remove_toolchain("0.5.0").await;

        client.stop_task(task.id).await.expect("stops the task");

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(ToolchainFailure::InUse { ref version })) if version == "0.4.1"
            ),
            "{refusal:?}"
        );
        assert_eq!(removal.expect("removes the version").version, "0.5.0");
        assert!(
            matches!(
                absent_result,
                Err(RequestFailure::Refusal(ToolchainFailure::Absent { .. }))
            ),
            "{absent_result:?}"
        );
        assert!(folder.join("0.4.1").is_dir() && !folder.join("0.5.0").exists());
    });
}

#[test]
fn should_remove_no_version_a_task_of_another_daemon_uses() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("shared", &["0.4.1", "0.5.0"], "task-reporter");
        let folder = toolchains.folder().to_owned();
        let task_daemon = TestDaemon::start_with_toolchains(None, Some(toolchains.clone())).await;
        let other_daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = task_daemon.connect_client().await;
        let mut start_message =
            TestDaemon::create_start_message(ProgramStandIn::TASK_REPORTER, &[], Vec::new(), true);

        start_message.task.toolchain = Some(create_toolchain_request("0.4.1", None));

        let task = client
            .start_task(&start_message)
            .await
            .expect("starts the task");
        let refusal = other_daemon
            .connect_client()
            .await
            .remove_toolchain("0.4.1")
            .await;

        client.stop_task(task.id).await.expect("stops the task");

        assert!(
            matches!(
                refusal,
                Err(RequestFailure::Refusal(ToolchainFailure::InUse { ref version })) if version == "0.4.1"
            ),
            "{refusal:?}"
        );
        assert!(folder.join("0.4.1").is_dir());
    });
}

#[test]
fn should_find_an_installed_version_without_installing_another() {
    run_local(async {
        let toolchains = TestDaemon::create_toolchain_store("find", &["0.4.1"], "task-reporter");
        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let toolchain = client
            .find_toolchain(&create_toolchain_request("0.4.0", Some("^0.4")))
            .await
            .expect("finds the version");
        let absent_result = client
            .find_toolchain(&create_toolchain_request("0.5.0", None))
            .await;

        assert_eq!(toolchain.version, "0.4.1");
        assert!(
            matches!(
                &absent_result,
                Err(RequestFailure::Refusal(ToolchainLookupFailure::Toolchain { message }))
                    if message == "greybel 0.5.0 is not installed"
            ),
            "{absent_result:?}"
        );
    });
}

#[test]
fn should_install_its_own_version_and_exit() {
    let feed = FeedServer::start(TestDaemon::VERSION);
    let store = TestDaemon::create_toolchain_store("installer", &[], "task-reporter");
    let output = TestDaemon::run_installer(&feed.url, store.folder());
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [
            format!(
                "Installing greybel {} in {}",
                TestDaemon::VERSION,
                store.folder().display()
            ),
            format!(
                "greybel {} is installed in {}",
                TestDaemon::VERSION,
                store.folder().join(TestDaemon::VERSION).display()
            ),
        ]
    );
    assert!(store.find_absent_programs(TestDaemon::VERSION).is_empty());
}

#[test]
fn should_download_the_version_once_when_installers_run_at_the_same_time() {
    let feed = FeedServer::start(TestDaemon::VERSION);
    let store = TestDaemon::create_toolchain_store("concurrent-installers", &[], "task-reporter");
    let outputs: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..3)
            .map(|_| scope.spawn(|| TestDaemon::run_installer(&feed.url, store.folder())))
            .collect();

        threads
            .into_iter()
            .map(|thread| thread.join().expect("the installer ends"))
            .collect()
    });

    for output in &outputs {
        assert!(output.status.success(), "{output:?}");
    }

    assert_eq!(feed.count_archive_requests(), 1);
    assert!(store.find_absent_programs(TestDaemon::VERSION).is_empty());
}

#[test]
fn should_name_the_failure_of_an_install_in_its_exit() {
    let store = TestDaemon::create_toolchain_store("failed-installer", &[], "task-reporter");
    let output = TestDaemon::run_installer("http://127.0.0.1:9", store.folder());

    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("release.json"),
        "{output:?}"
    );
    assert!(!store.folder().join(TestDaemon::VERSION).exists());
}

#[cfg(unix)]
#[test]
fn should_install_the_programs_of_a_folder_and_replace_an_installed_build() {
    let store = TestDaemon::create_toolchain_store("folder-installer", &[], "task-reporter");
    let programs = store.folder().with_extension("programs");
    let daemon_folder = store.folder().with_extension("daemon");

    TestDaemon::write_programs(&programs, "first");

    let first = TestDaemon::run_folder_installer(&programs, store.folder(), &daemon_folder);

    TestDaemon::write_programs(&programs, "second");

    let second = TestDaemon::run_folder_installer(&programs, store.folder(), &daemon_folder);
    let runtime = std::fs::read_to_string(
        store
            .folder()
            .join(TestDaemon::VERSION)
            .join("greybel-runtime"),
    )
    .expect("reads the runtime");

    assert!(first.status.success(), "{first:?}");
    assert!(second.status.success(), "{second:?}");
    assert!(runtime.contains("# second"), "{runtime}");
    assert!(store.find_absent_programs(TestDaemon::VERSION).is_empty());
}

#[cfg(unix)]
#[test]
fn should_stop_the_daemon_of_the_version_before_replacing_its_programs() {
    let store = TestDaemon::create_toolchain_store(
        "running-installer",
        &[TestDaemon::VERSION],
        "example-daemon",
    );
    let programs = store.folder().with_extension("programs");
    let daemon_folder = store.folder().with_extension("daemon");
    let (access, pid) = run_local(TestDaemon::start_process(&store, &daemon_folder));

    TestDaemon::write_programs(&programs, "build");

    let output = TestDaemon::run_folder_installer(&programs, store.folder(), &daemon_folder);

    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains(&format!(
            "Stopped the daemon on port {}, which ran greybel {}",
            access.port,
            TestDaemon::VERSION
        )),
        "{output:?}"
    );
    assert!(
        std::fs::read_to_string(
            store
                .folder()
                .join(TestDaemon::VERSION)
                .join("greybel-runtime")
        )
        .is_ok_and(|runtime| runtime.contains("# build"))
    );
    assert!(run_local(TestDaemon::wait_for_process_end(pid)));
}

#[cfg(unix)]
#[test]
fn should_make_a_start_during_the_replacement_wait_and_start_the_replaced_daemon() {
    let store = TestDaemon::create_toolchain_store(
        "locked-installer",
        &[TestDaemon::VERSION],
        "example-daemon",
    );
    let programs = store.folder().with_extension("programs");
    let daemon_folder = store.folder().with_extension("daemon");
    let original_spawn_log = store.folder().with_extension("original-spawn-log");
    let replacement_spawn_log = store.folder().with_extension("replacement-spawn-log");
    let daemon = store
        .folder()
        .join(TestDaemon::VERSION)
        .join("greybel-daemon");
    let _ = std::fs::remove_file(&original_spawn_log);
    let _ = std::fs::remove_file(&replacement_spawn_log);
    let (access, pid) = run_local(TestDaemon::start_process(&store, &daemon_folder));

    TestDaemon::write_programs(&programs, "build");
    TestDaemon::write_daemon_wrapper(&programs, &replacement_spawn_log);

    let installer = Command::new(
        TestDaemon::examples_folder()
            .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
    )
    .args(["toolchain", "install", "--from"])
    .arg(&programs)
    .arg("--toolchains")
    .arg(store.folder())
    .env("GREYBEL_DAEMON_FOLDER", &daemon_folder)
    .env("GREYBEL_TEST_RELEASE_FEED", "http://127.0.0.1:9")
    .env("GREYBEL_TEST_SWAP_DELAY", "2000")
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .spawn()
    .expect("the installer runs");
    let is_stopped = run_local(TestDaemon::wait_for_process_end(pid));
    let start = Command::new(&daemon)
        .arg("start")
        .args(["--port", &access.port.to_string(), "--idle-timeout", "5"])
        .arg("--token-file")
        .arg(&access.token_file)
        .arg("--toolchains")
        .arg(store.folder())
        .env("GREYBEL_TEST_SPAWN_LOG", &original_spawn_log)
        .output()
        .expect("the start runs");
    let install = installer.wait_with_output().expect("the installer ends");
    let stop = run_local(greybel_daemon_client::DaemonHostClient::stop(&access));

    assert_eq!(
        (
            is_stopped,
            start.status.success(),
            install.status.success(),
            TestDaemon::count_spawns(&original_spawn_log),
            TestDaemon::count_spawns(&replacement_spawn_log),
            stop.is_ok_and(|result| result),
        ),
        (true, true, true, 0, 1, true),
        "{start:?} {install:?}"
    );
}

#[cfg(unix)]
#[test]
fn should_stop_only_the_daemon_of_the_store_before_replacing_its_programs() {
    let store = TestDaemon::create_toolchain_store(
        "store-installer",
        &[TestDaemon::VERSION],
        "example-daemon",
    );
    let other_store = TestDaemon::create_toolchain_store(
        "other-store-installer",
        &[TestDaemon::VERSION],
        "example-daemon",
    );
    let link = store.folder().with_extension("link");
    let programs = store.folder().with_extension("programs");
    let daemon_folder = store.folder().with_extension("daemon");
    let _ = std::fs::remove_file(&link);

    std::os::unix::fs::symlink(store.folder(), &link).expect("links the store");

    let symlink_store = greybel_toolchain::ToolchainStore::new(
        link,
        greybel_toolchain::ReleaseFeed::from_url("http://127.0.0.1:9"),
        "greybel-daemon-test",
    );
    let (access, pid) = run_local(TestDaemon::start_process(&symlink_store, &daemon_folder));
    let (other_access, other_pid) =
        run_local(TestDaemon::start_process(&other_store, &daemon_folder));

    TestDaemon::write_programs(&programs, "build");

    let output = TestDaemon::run_folder_installer(&programs, store.folder(), &daemon_folder);
    let is_complete = run_local(TestDaemon::wait_for_process_end(pid));
    let is_other_active = TestDaemon::is_process_running(other_pid);
    let other_stop = run_local(greybel_daemon_client::DaemonHostClient::stop(&other_access));
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        (
            stdout.contains(&format!("Stopped the daemon on port {},", access.port)),
            stdout.contains(&format!(
                "Stopped the daemon on port {},",
                other_access.port
            )),
            is_complete,
            is_other_active,
            other_stop.is_ok_and(|result| result),
        ),
        (true, false, true, true, true),
        "{output:?}"
    );
    assert!(
        std::fs::read_to_string(
            store
                .folder()
                .join(TestDaemon::VERSION)
                .join("greybel-runtime")
        )
        .is_ok_and(|runtime| runtime.contains("# build"))
    );
}

#[test]
fn should_stop_the_daemon_of_a_port_and_succeed_without_one() {
    let store = TestDaemon::create_toolchain_store(
        "stopped-daemon",
        &[TestDaemon::VERSION],
        "example-daemon",
    );
    let daemon_folder = store.folder().with_extension("daemon");
    let (access, pid) = run_local(TestDaemon::start_process(&store, &daemon_folder));
    let run = || {
        Command::new(
            TestDaemon::examples_folder()
                .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
        )
        .args(["stop", "--port", &access.port.to_string(), "--token-file"])
        .arg(&access.token_file)
        .output()
        .expect("the daemon program runs")
    };
    let first = run();
    let is_complete = run_local(TestDaemon::wait_for_process_end(pid));
    let second = run();

    assert!(first.status.success(), "{first:?}");
    assert!(second.status.success(), "{second:?}");
    assert_eq!(
        (
            String::from_utf8_lossy(&first.stdout).trim(),
            is_complete,
            String::from_utf8_lossy(&second.stdout).trim()
        ),
        (
            format!("The daemon on port {} stopped.", access.port).as_str(),
            true,
            format!("No daemon runs on port {}.", access.port).as_str()
        )
    );
}
