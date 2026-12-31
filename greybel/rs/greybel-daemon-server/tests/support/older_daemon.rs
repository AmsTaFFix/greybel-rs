use std::io::{BufRead as _, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use greybel_daemon_client::{DaemonCommand, DaemonHostClient, DaemonUpdate};
use greybel_daemon_server::DaemonAccess;
use greybel_test_support::port::PortProbe;
use greybel_toolchain::{ReleaseArchive, ToolchainStore};

use super::daemon::TestDaemon;

/// The daemon's duplex core is one major version behind; the store also contains the current version.
pub struct OlderDaemon {
    pub access: DaemonAccess,
    store: ToolchainStore,
    child: Child,
}

impl OlderDaemon {
    pub const UPDATE: DaemonUpdate<'static> = DaemonUpdate {
        version: Some(TestDaemon::VERSION),
        requirement: None,
        force: false,
    };
    pub const VERSION: &str = "0.0.0";

    pub fn start(name: &str) -> Self {
        let store =
            TestDaemon::create_toolchain_store(name, &[TestDaemon::VERSION], "example-daemon");

        std::fs::create_dir_all(store.folder().join(Self::VERSION))
            .expect("creates the version's folder");

        for program in ["greybel", "greybel-daemon"] {
            TestDaemon::add_example(&store, Self::VERSION, "older-daemon", program);
        }

        let port = PortProbe::find();
        let access = DaemonAccess {
            port,
            token_file: store.folder().join(format!("{port}.token")),
        };
        let mut child = Command::new(ReleaseArchive::resolve_program_path(
            &store.folder().join(Self::VERSION),
            "greybel-daemon",
        ))
        .args(["--port", &port.to_string()])
        .arg("--token-file")
        .arg(&access.token_file)
        .stdout(Stdio::piped())
        .spawn()
        .expect("the daemon starts");
        let mut line = String::new();

        BufReader::new(child.stdout.take().expect("the daemon's output"))
            .read_line(&mut line)
            .expect("reads the daemon's port");

        Self {
            access,
            store,
            child,
        }
    }

    pub fn add_active_task(&self) {
        std::fs::write(self.version_folder().join("running-task"), "")
            .expect("adds the running task");
    }

    pub fn remove_programs(&self) {
        for program in ["greybel", "greybel-daemon"] {
            let path = ReleaseArchive::resolve_program_path(&self.version_folder(), program);

            // Windows refuses to remove a running program but can rename it.
            std::fs::rename(&path, path.with_extension("removed")).expect("removes the program");
        }
    }

    pub fn create_command(&self) -> DaemonCommand {
        DaemonCommand::new(
            ReleaseArchive::resolve_program_path(
                &self.store.folder().join(TestDaemon::VERSION),
                "greybel-daemon",
            ),
            [
                "--toolchains".into(),
                self.store.folder().as_os_str().to_owned(),
            ],
            TestDaemon::WAIT,
        )
    }

    pub async fn stop_replacement(&self) {
        DaemonHostClient::connect(&self.access)
            .await
            .expect("connects to the new daemon")
            .shutdown()
            .await;
    }

    fn version_folder(&self) -> PathBuf {
        self.store.folder().join(Self::VERSION)
    }
}

impl Drop for OlderDaemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(self.store.folder());
    }
}
