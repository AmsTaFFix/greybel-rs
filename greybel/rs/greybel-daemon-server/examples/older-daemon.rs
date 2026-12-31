//! Stands in for `greybel-daemon` and `greybel` 1.0.3, whose duplex core is a major version older.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};
use greybel_daemon_server::{DaemonAccess, DaemonProcess, DaemonRun};
use greybel_toolchain::ReleaseArchive;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpListener;

/// What greybel-daemon 1.0.3 sends once a client connects: a batch of duplex core 1 with a `Listen` frame for the
/// daemon channel and one for the daemon-host channel.
const LISTEN_OF_DAEMON_1_0_3: [u8; 26] = [
    0x19, 0x01, 0x02, 0x00, 0x01, 0xf4, 0x1e, 0xd3, 0x55, 0x00, 0x00, 0x00, 0x00, 0x01, 0x84, 0x00,
    0x01, 0x45, 0x64, 0xb6, 0x9a, 0x00, 0x00, 0x00, 0x00, 0x84,
];

#[derive(Parser)]
struct OlderDaemon {
    #[command(subcommand)]
    action: Option<Action>,
    #[command(flatten)]
    options: DaemonOptions,
}

#[derive(Args)]
struct DaemonOptions {
    #[arg(long, default_value_t = 0)]
    port: u16,
    #[arg(long)]
    token_file: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Action {
    Stop(DaemonOptions),
    #[command(subcommand)]
    Daemon(ClientAction),
}

#[derive(Subcommand)]
enum ClientAction {
    Update {
        #[arg(long)]
        port: u16,
        #[arg(long)]
        version: String,
        #[arg(long)]
        force: bool,
    },
}

impl DaemonOptions {
    fn into_access(self) -> DaemonAccess {
        DaemonAccess {
            port: self.port,
            token_file: self.token_file.expect("a token file"),
        }
    }
}

impl OlderDaemon {
    const START_TIMEOUT: Duration = Duration::from_secs(20);
    /// While the file is beside the program, the daemon has a running task.
    const TASK_FILE: &str = "running-task";

    async fn run(self) -> Result<(), String> {
        match self.action {
            None => Self::serve(&self.options.into_access()).await,
            Some(Action::Stop(options)) => Self::stop(&options.into_access()),
            Some(Action::Daemon(ClientAction::Update {
                port,
                version,
                force,
            })) => Self::update(&DaemonAccess::from_port(port), &version, force).await,
        }
    }

    fn find_version_folder() -> PathBuf {
        std::env::current_exe()
            .expect("the program's path")
            .parent()
            .expect("the version's folder")
            .to_owned()
    }

    async fn serve(access: &DaemonAccess) -> Result<(), String> {
        let version_folder = Self::find_version_folder();
        let run = DaemonRun {
            pid: std::process::id(),
            port: access.port,
            toolchain: version_folder
                .file_name()
                .expect("the version")
                .to_string_lossy()
                .into_owned(),
            toolchain_folder: version_folder.parent().map(Path::to_owned),
            start_unix_millis: 0,
        };
        let mut run_lock = access
            .run_lock()
            .try_acquire()
            .expect("opens the run lock")
            .expect("no other daemon runs");

        run_lock.write(&run.to_text()).expect("writes the run lock");
        std::fs::write(&access.token_file, "token").expect("writes the token");

        let listener = TcpListener::bind(("127.0.0.1", access.port))
            .await
            .expect("listens");

        println!("{}", access.port);
        std::io::stdout().flush().expect("writes the port");

        loop {
            let (mut socket, _) = listener.accept().await.expect("a connection");

            tokio::spawn(async move {
                let _ = socket.write_all(&LISTEN_OF_DAEMON_1_0_3).await;
                let _ = tokio::io::copy(&mut socket, &mut tokio::io::sink()).await;
            });
        }
    }

    fn stop(access: &DaemonAccess) -> Result<(), String> {
        let lock = access.run_lock();
        let run = DaemonRun::find(&lock)
            .expect("reads the run lock")
            .ok_or("no daemon runs")?;

        DaemonRun::kill(&lock, run.pid).expect("ends the daemon");

        Ok(())
    }

    async fn update(access: &DaemonAccess, version: &str, force: bool) -> Result<(), String> {
        let version_folder = Self::find_version_folder();

        if !force && version_folder.join(Self::TASK_FILE).exists() {
            return Err(format!(
                "The Greybel daemon on port {} requires an update but has running tasks: 2 (greybel run). Wait for \
                 them to end, or run `greybel daemon update --force`, which stops them.",
                access.port
            ));
        }

        Self::stop(access)?;

        let store = version_folder.parent().expect("the toolchain store");

        DaemonProcess::new(
            ReleaseArchive::resolve_program_path(&store.join(version), "greybel-daemon"),
            ["--toolchains".into(), store.as_os_str().to_owned()],
            Self::START_TIMEOUT,
        )
        .start(access)
        .await
        .map_err(|failure| format!("{failure:?}"))?;

        Ok(())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match OlderDaemon::parse().run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Daemon error: {message}");

            ExitCode::FAILURE
        }
    }
}
