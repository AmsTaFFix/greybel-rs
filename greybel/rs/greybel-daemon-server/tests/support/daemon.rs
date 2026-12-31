use std::ffi::OsString;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio as ProcessStdio};
use std::sync::Once;
use std::time::Duration;

use greybel_daemon_client::{DaemonClient, DaemonCommand};
use greybel_daemon_server::protocol::client::{
    Program, RelayChannel, ServiceKey, ServiceParameter, ServiceScope, ServiceUse, StartTask,
    TaskDescription, TaskInfo, TaskKind,
};
use greybel_daemon_server::{DaemonAccess, DaemonProcess, DaemonRun, NativeDaemon, NativeOptions};
use greybel_test_support::examples::ExampleFolder;
use greybel_test_support::port::PortProbe;
use greybel_toolchain::{ReleaseArchive, ReleaseFeed, ToolchainStore};
use tokio::task::LocalSet;

use super::stand_in::ProgramStandIn;

pub fn run_local<F: Future>(test: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, test)
}

pub struct TestDaemon {
    pub access: DaemonAccess,
}

impl TestDaemon {
    pub const VERSION: &str = "0.0.1";
    pub const WAIT: Duration = Duration::from_secs(20);

    pub async fn start(idle_timeout: Option<Duration>) -> Self {
        Self::start_with_toolchains(idle_timeout, Some(Self::create_example_store())).await
    }

    pub async fn start_with_toolchains(
        idle_timeout: Option<Duration>,
        toolchains: Option<ToolchainStore>,
    ) -> Self {
        let port = PortProbe::find();
        let access = DaemonAccess {
            port,
            token_file: std::env::temp_dir().join(format!(
                "greybel-daemon-{}-{port}.token",
                std::process::id()
            )),
        };
        let options = NativeOptions {
            access: access.clone(),
            idle_timeout,
            toolchains,
            version: Self::VERSION.to_owned(),
        };

        tokio::task::spawn_local(async move {
            let _ = NativeDaemon::serve(options).await;
        });

        for _ in 0..100 {
            if DaemonClient::connect(&access).await.is_ok() {
                return Self { access };
            }

            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        panic!("the daemon listens on port {port}");
    }

    pub async fn start_process(
        store: &ToolchainStore,
        daemon_folder: &Path,
    ) -> (DaemonAccess, u32) {
        let port = PortProbe::find();
        let access = DaemonAccess {
            port,
            token_file: daemon_folder.join(format!("{port}.token")),
        };
        let launch = DaemonProcess::new(
            ReleaseArchive::resolve_program_path(
                &store.folder().join(Self::VERSION),
                "greybel-daemon",
            ),
            [
                OsString::from("--toolchains"),
                store.folder().as_os_str().to_owned(),
            ],
            Self::WAIT,
        )
        .start(&access)
        .await
        .expect("the daemon starts");

        (access, launch.pid.expect("the daemon runs"))
    }

    #[cfg(unix)]
    pub fn write_programs(folder: &Path, comment: &str) {
        use std::os::unix::fs::PermissionsExt;

        let _ = std::fs::remove_dir_all(folder);

        std::fs::create_dir_all(folder).expect("creates the programs' folder");

        for name in ReleaseArchive::PROGRAMS {
            let path = folder.join(name);

            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\n# {comment}\necho \"{name} {}\"\n",
                    Self::VERSION
                ),
            )
            .expect("writes the program");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .expect("makes the program executable");
        }
    }

    #[cfg(unix)]
    pub fn write_daemon_wrapper(folder: &Path, spawn_log: &Path) {
        use std::os::unix::fs::PermissionsExt;

        let path = folder.join("greybel-daemon");
        let program = Self::examples_folder().join("example-daemon");

        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then echo \"greybel-daemon {}\"; exit 0; fi\n\
                 GREYBEL_TEST_SPAWN_LOG=\"{}\" exec \"{}\" \"$@\"\n",
                Self::VERSION,
                spawn_log.display(),
                program.display()
            ),
        )
        .expect("writes the daemon");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("makes the daemon executable");
    }

    pub fn run_installer(feed: &str, store: &Path) -> Output {
        Command::new(
            Self::examples_folder().join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
        )
        .args(["toolchain", "install", "--toolchains"])
        .arg(store)
        .env("GREYBEL_TEST_RELEASE_FEED", feed)
        .output()
        .expect("the installer runs")
    }

    pub fn run_folder_installer(programs: &Path, store: &Path, daemon_folder: &Path) -> Output {
        Command::new(
            Self::examples_folder().join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
        )
        .args(["toolchain", "install", "--from"])
        .arg(programs)
        .arg("--toolchains")
        .arg(store)
        .env("GREYBEL_DAEMON_FOLDER", daemon_folder)
        .env("GREYBEL_TEST_RELEASE_FEED", "http://127.0.0.1:9")
        .output()
        .expect("the installer runs")
    }

    pub async fn connect_client(&self) -> DaemonClient {
        DaemonClient::connect(&self.access)
            .await
            .expect("connects to the daemon")
    }

    pub async fn wait_for(
        client: &DaemonClient,
        id: u64,
        condition: impl Fn(&TaskInfo) -> bool,
    ) -> TaskInfo {
        let deadline = tokio::time::Instant::now() + Self::WAIT;

        loop {
            let task = client.describe_task(id).await.expect("describes the task");

            if condition(&task) {
                return task;
            }

            assert!(
                tokio::time::Instant::now() < deadline,
                "task {id} reached the condition in time"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub fn is_process_running(pid: u32) -> bool {
        let output = if cfg!(windows) {
            std::process::Command::new("tasklist")
                .args(["/FO", "CSV", "/NH", "/FI", &format!("PID eq {pid}")])
                .output()
        } else {
            std::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output()
        }
        .expect("lists the process");
        let text = String::from_utf8_lossy(&output.stdout);

        if cfg!(windows) {
            text.contains(&format!("\"{pid}\""))
        } else {
            !text.trim().is_empty() && !text.trim().starts_with('Z')
        }
    }

    pub async fn wait_for_process_end(pid: u32) -> bool {
        let deadline = tokio::time::Instant::now() + Self::WAIT;

        while Self::is_process_running(pid) {
            if tokio::time::Instant::now() >= deadline {
                return false;
            }

            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        true
    }

    pub fn create_world_service_key(seed: &str) -> ServiceKey {
        ServiceKey {
            name: "world".to_owned(),
            parameters: vec![ServiceParameter::Text {
                value: seed.to_owned(),
            }],
        }
    }

    pub fn create_task_with_shared_service(
        seed: &str,
        service: TaskDescription,
    ) -> StartTask<'static> {
        let mut start_message = Self::create_start_message(
            ProgramStandIn::ENDPOINT_SERVICE,
            &["task"],
            Vec::new(),
            false,
        );

        start_message.services = vec![ServiceUse {
            key: Self::create_world_service_key(seed),
            task: service,
            channel: 1,
            endpoint_argument: Some("--world".to_owned()),
            scope: ServiceScope::Shared,
        }]
        .into();

        start_message
    }

    pub fn create_start_message(
        program: Program,
        arguments: &[&str],
        relays: Vec<RelayChannel>,
        detached: bool,
    ) -> StartTask<'static> {
        StartTask {
            task: TaskDescription {
                program,
                arguments: arguments
                    .iter()
                    .map(|argument| (*argument).to_owned())
                    .collect(),
                folder: None,
                kind: TaskKind::Run,
                title: format!("Running {program}"),
                toolchain: None,
                detached,
            },
            services: Vec::new().into(),
            relays: relays.into(),
        }
    }

    /// Every program of each version is a copy of `example`.
    pub fn create_toolchain_store(name: &str, versions: &[&str], example: &str) -> ToolchainStore {
        let folder =
            std::env::temp_dir().join(format!("greybel-daemon-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);

        for version in versions {
            std::fs::create_dir_all(folder.join(version)).expect("creates the version's folder");

            for name in ReleaseArchive::PROGRAMS {
                std::fs::copy(
                    Self::examples_folder()
                        .join(format!("{example}{}", std::env::consts::EXE_SUFFIX)),
                    ReleaseArchive::resolve_program_path(&folder.join(version), name),
                )
                .expect("copies the program");
            }
        }

        ToolchainStore::new(
            folder,
            ReleaseFeed::from_url("http://127.0.0.1:9"),
            "greybel-daemon-test",
        )
    }

    /// Uses a new file because macOS cannot start an executable overwritten in place.
    pub fn add_example(store: &ToolchainStore, version: &str, example: &str, name: &str) {
        let suffix = std::env::consts::EXE_SUFFIX;
        let program = store.folder().join(version).join(format!("{name}{suffix}"));
        let _ = std::fs::remove_file(&program);

        std::fs::copy(
            Self::examples_folder().join(format!("{example}{suffix}")),
            &program,
        )
        .expect("copies the example");
    }

    pub fn create_example_store() -> ToolchainStore {
        static STAND_INS: Once = Once::new();

        let folder = ExampleFolder::instance().create_store(Self::VERSION);

        STAND_INS.call_once(|| {
            ProgramStandIn::install(&Self::examples_folder(), &folder.join(Self::VERSION));
        });

        ToolchainStore::new(
            folder,
            ReleaseFeed::from_url("http://127.0.0.1:9"),
            "greybel-daemon-test",
        )
    }

    pub fn create_example_command(idle_timeout: Duration) -> DaemonCommand {
        let store = Self::create_example_store();

        DaemonCommand::new(
            store
                .folder()
                .join(Self::VERSION)
                .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
            [
                OsString::from("--toolchains"),
                store.folder().as_os_str().to_owned(),
            ],
            idle_timeout,
        )
    }

    pub fn example_program() -> PathBuf {
        Self::create_example_store()
            .folder()
            .join(Self::VERSION)
            .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX))
    }

    pub fn create_spawn_log_command(spawn_log: &Path, idle_timeout: Duration) -> DaemonCommand {
        let store = Self::create_example_store();

        DaemonCommand::new(
            Self::example_program(),
            [
                OsString::from("--spawn-log"),
                spawn_log.as_os_str().to_owned(),
                OsString::from("--toolchains"),
                store.folder().as_os_str().to_owned(),
            ],
            idle_timeout,
        )
    }

    pub fn create_start_command(access: &DaemonAccess, spawn_log: &Path) -> Command {
        let mut command = Command::new(Self::example_program());

        command
            .arg("start")
            .args(["--port", &access.port.to_string(), "--idle-timeout", "5"])
            .arg("--token-file")
            .arg(&access.token_file)
            .arg("--toolchains")
            .arg(Self::create_example_store().folder())
            .env("GREYBEL_TEST_SPAWN_LOG", spawn_log);

        command
    }

    pub fn start_process_at_stage(access: &DaemonAccess, stage: &str) -> Child {
        let mut daemon = Command::new(Self::example_program())
            .args(["--port", &access.port.to_string(), "--idle-timeout", "0"])
            .arg("--token-file")
            .arg(&access.token_file)
            .env("GREYBEL_TEST_DAEMON_BLOCK", stage)
            .stdout(ProcessStdio::piped())
            .stderr(ProcessStdio::null())
            .spawn()
            .expect("the daemon starts");

        if stage == "loop" {
            let mut line = String::new();

            BufReader::new(daemon.stdout.take().expect("the daemon's output"))
                .read_line(&mut line)
                .expect("reads the daemon's port");
        } else {
            let deadline = std::time::Instant::now() + Self::WAIT;

            while DaemonRun::find(&access.run_lock())
                .expect("reads the run lock")
                .is_none()
            {
                assert!(
                    std::time::Instant::now() < deadline,
                    "the daemon takes the run lock"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        daemon
    }

    pub fn count_spawns(spawn_log: &Path) -> usize {
        std::fs::read_to_string(spawn_log)
            .map(|text| text.lines().count())
            .unwrap_or_default()
    }

    pub fn examples_folder() -> PathBuf {
        ExampleFolder::instance().folder().to_owned()
    }
}
