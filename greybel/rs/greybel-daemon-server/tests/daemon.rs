use std::sync::{Arc, Barrier, mpsc};
use std::time::Duration;

use greybel_daemon_client::{DaemonClient, RequestFailure};
use greybel_daemon_server::protocol::client::{
    Program, StartFailure, TaskEnd, TaskProgress, Workspace,
};
use greybel_daemon_server::{DaemonAccess, DaemonRun, NativeDaemon, NativeOptions};
use greybel_test_support::TempFolder;
use greybel_test_support::port::PortProbe;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpListener;

use crate::support::daemon::{TestDaemon, run_local};
use crate::support::stand_in::ProgramStandIn;

#[test]
fn should_record_what_a_program_reports_and_stop_it_on_request() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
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
        let reported_task =
            TestDaemon::wait_for(&client, task.id, |task| !task.log.is_empty()).await;

        client.stop_task(task.id).await.expect("stops the task");

        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(
            (
                reported_task.progress,
                reported_task.state.as_deref(),
                reported_task.output.as_deref(),
                reported_task.log,
                ended_task.end,
            ),
            (
                Some(TaskProgress {
                    text: "Creating files".to_owned(),
                    current: Some(2),
                    total: Some(5),
                }),
                Some("waits for the stop"),
                Some("hello"),
                vec!["reported".to_owned()],
                Some(TaskEnd::Termination {
                    reason: "it was stopped".to_owned(),
                }),
            )
        );
    });
}

#[test]
fn should_kill_a_program_that_ignores_the_stop_request() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start_task(&TestDaemon::create_start_message(
                ProgramStandIn::TASK_REPORTER,
                &["ignore-stop"],
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");

        TestDaemon::wait_for(&client, task.id, |task| task.state.is_some()).await;
        client.stop_task(task.id).await.expect("stops the task");

        let ended_task = TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert_eq!(
            (ended_task.end, ended_task.pid),
            (
                Some(TaskEnd::Termination {
                    reason: "it was stopped".to_owned(),
                }),
                None
            )
        );
    });
}

#[test]
fn should_end_the_descendants_of_a_stopped_task() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let client = daemon.connect_client().await;
        let task = client
            .start_task(&TestDaemon::create_start_message(
                ProgramStandIn::TASK_REPORTER,
                &["ignore-stop", "spawn-descendant"],
                Vec::new(),
                true,
            ))
            .await
            .expect("starts the task");
        let descendant_task = TestDaemon::wait_for(&client, task.id, |task| {
            task.log.iter().any(|line| line.starts_with("descendant:"))
        })
        .await;
        let descendant: u32 = descendant_task
            .log
            .iter()
            .find_map(|line| line.strip_prefix("descendant:"))
            .and_then(|pid| pid.parse().ok())
            .expect("the descendant's process id");
        let is_running_before_stop = TestDaemon::is_process_running(descendant);

        client.stop_task(task.id).await.expect("stops the task");
        TestDaemon::wait_for(&client, task.id, |task| task.end.is_some()).await;

        assert!(is_running_before_stop && TestDaemon::wait_for_process_end(descendant).await);
    });
}

#[test]
fn should_refuse_a_version_that_lacks_a_program() {
    run_local(async {
        let toolchains =
            TestDaemon::create_toolchain_store("lacking", &[TestDaemon::VERSION], "task-reporter");
        let program = Program::Doctor;

        std::fs::remove_file(
            toolchains
                .folder()
                .join(TestDaemon::VERSION)
                .join(ProgramStandIn::platform_executable_name(program)),
        )
        .expect("removes the program");

        let daemon = TestDaemon::start_with_toolchains(None, Some(toolchains)).await;
        let client = daemon.connect_client().await;
        let refusal = client
            .start_task(&TestDaemon::create_start_message(
                program,
                &[],
                Vec::new(),
                true,
            ))
            .await;

        assert!(
            matches!(
                &refusal,
                Err(RequestFailure::Refusal(StartFailure::Toolchain { message }))
                    if message.ends_with(&format!("lacks {}", ProgramStandIn::platform_executable_name(program)))
            ),
            "{refusal:?}"
        );
    });
}

#[test]
fn should_list_the_workspaces_of_open_connections() {
    run_local(async {
        let daemon = TestDaemon::start(None).await;
        let editor = daemon.connect_client().await;
        let workspace = Workspace {
            folder: "/projects/viper".to_owned(),
            name: "viper".to_owned(),
            client: "VS Code".to_owned(),
        };

        editor.open_workspace(workspace.clone());

        let other_client = daemon.connect_client().await;
        let open_workspaces = other_client
            .list_workspaces()
            .await
            .expect("lists the workspaces");

        editor
            .channel()
            .close(duplex_core::ErrorCode::ClosedChannel);
        tokio::time::sleep(Duration::from_millis(100)).await;

        let workspaces_after_close = other_client
            .list_workspaces()
            .await
            .expect("lists the workspaces");

        assert_eq!(
            (open_workspaces, workspaces_after_close),
            (vec![workspace], Vec::new())
        );
    });
}

#[test]
fn should_start_a_daemon_when_the_daemon_on_its_port_closes_the_connection_while_it_stops() {
    run_local(async {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("binds a port");
        let port = listener.local_addr().expect("the bound port").port();
        let access = DaemonAccess {
            port,
            token_file: std::env::temp_dir().join(format!(
                "greybel-daemon-{}-{port}.token",
                std::process::id()
            )),
        };

        std::fs::write(&access.token_file, "previous").expect("writes the previous daemon's token");
        tokio::task::spawn_local(async move {
            let (connection, _) = listener.accept().await.expect("accepts the client");

            drop(listener);
            drop(connection);
        });

        let command = TestDaemon::create_example_command(Duration::from_secs(5));
        let client = DaemonClient::connect_or_start(&access, &command)
            .await
            .expect("starts a daemon");

        assert_eq!(client.info().version, "0.0.1");
    });
}

#[test]
fn should_name_the_port_setting_when_another_program_uses_the_daemon_port() {
    run_local(async {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("binds a port");
        let port = listener.local_addr().expect("the bound port").port();
        let folder = TempFolder::new("greybel-other-program", std::iter::empty::<(&str, &str)>());
        let access = DaemonAccess {
            port,
            token_file: folder.path().join(format!("{port}.token")),
        };

        tokio::task::spawn_local(async move {
            let mut connections = Vec::new();

            while let Ok((mut connection, _)) = listener.accept().await {
                let _ = connection.write_all(&[0xff; 64]).await;

                connections.push(connection);
            }
        });

        let command = TestDaemon::create_example_command(Duration::from_secs(5));
        let without_token = DaemonClient::connect_or_start(&access, &command)
            .await
            .err()
            .map(|failure| failure.to_string());

        std::fs::write(&access.token_file, "token").expect("writes a token file");

        let with_token = DaemonClient::connect_or_start(&access, &command)
            .await
            .err()
            .map(|failure| failure.to_string());
        let message = format!(
            "port {port} is used by another program or another user's Greybel daemon; choose another port with --daemon-port \
             or GREYBEL_DAEMON_PORT, or with greybel.daemon.port in VS Code"
        );

        assert_eq!(
            (without_token.as_deref(), with_token.as_deref()),
            (Some(message.as_str()), Some(message.as_str()))
        );
    });
}

#[cfg(unix)]
#[test]
fn should_kill_a_started_daemon_that_doesnt_respond_in_time() {
    use std::os::unix::fs::PermissionsExt as _;

    use greybel_daemon_client::{ConnectFailure, DaemonCommand};
    use greybel_test_support::port::PortProbe;

    run_local(async {
        let folder = TempFolder::new(
            "greybel-unresponsive-daemon",
            std::iter::empty::<(&str, &str)>(),
        );
        let program = folder.path().join("greybel-daemon");
        let pid_file = folder.path().join("pid");

        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\necho $$ > \"{}\"\nexec sleep 600\n",
                pid_file.display()
            ),
        )
        .expect("writes the script");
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
        let pid = std::fs::read_to_string(&pid_file).expect("reads the daemon's pid");
        let is_alive = std::process::Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .expect("runs kill")
            .success();

        assert!(
            matches!(failure, ConnectFailure::Unresponsive { .. }),
            "{failure}"
        );
        assert!(
            failure.to_string().starts_with(&format!(
                "the daemon couldn't start: {} didn't respond within 30 s and was stopped; see ",
                program.display()
            )),
            "{failure}"
        );
        assert!(!is_alive, "the daemon {} runs", pid.trim());
    });
}

#[test]
fn should_stop_after_the_idle_timeout_without_connections_or_tasks() {
    run_local(async {
        // Windows takes a second to refuse a connection, which waiting for the daemon to listen may take.
        let idle_timeout = Duration::from_secs(3);
        let daemon = TestDaemon::start(Some(idle_timeout)).await;
        let client = daemon.connect_client().await;

        tokio::time::sleep(idle_timeout + Duration::from_millis(500)).await;

        let is_reachable_with_client = DaemonClient::connect(&daemon.access).await.is_ok();

        drop(client);
        tokio::time::sleep(idle_timeout * 2).await;

        let is_reachable_after_idle = DaemonClient::connect(&daemon.access).await.is_ok();

        assert_eq!(
            (is_reachable_with_client, is_reachable_after_idle),
            (true, false)
        );
    });
}

#[test]
fn should_remove_its_token_file_when_it_stops() {
    run_local(async {
        let idle_timeout = Duration::from_secs(1);
        let daemon = TestDaemon::start(Some(idle_timeout)).await;
        let has_token_at_start = daemon.access.token_file.exists();

        tokio::time::sleep(idle_timeout * 4).await;

        assert_eq!(
            (has_token_at_start, daemon.access.token_file.exists()),
            (true, false)
        );
    });
}

#[test]
fn should_remove_its_run_lock_when_it_stops() {
    run_local(async {
        let idle_timeout = Duration::from_secs(1);
        let daemon = TestDaemon::start(Some(idle_timeout)).await;
        let lock = daemon.access.run_lock();
        let run = DaemonRun::find(&lock).expect("reads the run lock");

        tokio::time::sleep(idle_timeout * 4).await;

        assert_eq!(
            (
                run.map(|run| (run.pid, run.port, run.toolchain)),
                lock.path().exists()
            ),
            (
                Some((
                    std::process::id(),
                    daemon.access.port,
                    TestDaemon::VERSION.to_owned()
                )),
                false
            )
        );
    });
}

#[test]
fn should_refuse_to_serve_beside_the_daemon_that_has_the_run_lock() {
    let folder = TempFolder::new("greybel-run-lock", std::iter::empty::<(&str, &str)>());
    let access = DaemonAccess {
        port: PortProbe::find(),
        token_file: folder.path().join("daemon.token"),
    };
    let mut run_lock = access
        .run_lock()
        .try_acquire()
        .expect("takes the run lock")
        .expect("the run lock is free");

    run_lock
        .write(
            &DaemonRun {
                pid: 4242,
                port: access.port,
                toolchain: TestDaemon::VERSION.to_owned(),
                toolchain_folder: None,
                start_unix_millis: 0,
            }
            .to_text(),
        )
        .expect("writes the run");

    let failure = run_local(NativeDaemon::serve(NativeOptions {
        access: access.clone(),
        idle_timeout: Some(Duration::from_secs(1)),
        toolchains: None,
        version: TestDaemon::VERSION.to_owned(),
    }))
    .err()
    .map(|error| error.to_string());

    assert_eq!(
        (failure, access.token_file.exists()),
        (
            Some(format!(
                "another greybel-daemon (PID 4242) already runs on port {}",
                access.port
            )),
            false
        )
    );
}

#[test]
fn should_read_the_port_of_a_token_file_and_skip_other_files() {
    let folder = std::path::Path::new("daemon");
    let to_port =
        |name: &str| DaemonAccess::from_token_file(folder.join(name)).map(|access| access.port);

    assert_eq!(
        (
            to_port("41799.token"),
            to_port("41799.token.123"),
            to_port("daemon.token"),
            to_port("41799.log"),
        ),
        (Some(41799), None, None, None)
    );
}

#[test]
fn should_retain_the_token_file_of_a_daemon_that_replaced_it() {
    run_local(async {
        let idle_timeout = Duration::from_secs(1);
        let daemon = TestDaemon::start(Some(idle_timeout)).await;
        let replacement_token = "replacement";

        std::fs::write(&daemon.access.token_file, replacement_token)
            .expect("writes the replacement's token");
        tokio::time::sleep(idle_timeout * 4).await;

        let file_token = daemon.access.read_token().ok();

        let _ = std::fs::remove_file(&daemon.access.token_file);

        assert_eq!(file_token.as_deref(), Some(replacement_token));
    });
}

#[test]
fn should_accept_its_token_file_when_daemons_start_at_the_same_time() {
    const DAEMON_COUNT: usize = 8;

    for _ in 0..5 {
        let port = PortProbe::find();
        let access = DaemonAccess {
            port,
            token_file: std::env::temp_dir().join(format!(
                "greybel-daemon-{}-{port}.token",
                std::process::id()
            )),
        };
        let barrier = Arc::new(Barrier::new(DAEMON_COUNT));
        let (sender, receiver) = mpsc::channel();
        let threads: Vec<_> = (0..DAEMON_COUNT)
            .map(|_| {
                let options = NativeOptions {
                    access: access.clone(),
                    idle_timeout: Some(Duration::from_secs(1)),
                    toolchains: None,
                    version: TestDaemon::VERSION.to_owned(),
                };
                let barrier = Arc::clone(&barrier);
                let sender = sender.clone();

                std::thread::spawn(move || {
                    barrier.wait();

                    let _ = run_local(NativeDaemon::serve(options));
                    let _ = sender.send(());
                })
            })
            .collect();

        for _ in 1..DAEMON_COUNT {
            receiver
                .recv_timeout(TestDaemon::WAIT)
                .expect("the daemons that can't listen end");
        }

        let is_connected = run_local(async { DaemonClient::connect(&access).await.is_ok() });

        for thread in threads {
            thread.join().expect("the daemon ends");
        }

        assert!(is_connected, "port {port}");
    }
}
