pub mod store;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use duplex_client_driver_stream::{ClientStream, StreamOptions};
use greybel_daemon_client::{DaemonClient, DaemonCommand};
use greybel_daemon_server::{DaemonAccess, NativeDaemon, NativeOptions};
use greybel_runtime_client::{WorldServerCommand, WorldService, WorldServiceFailure};
use greybel_test_support::interpreter::{create_inline_provider, create_snapshot_options};
use greybel_test_support::port::PortProbe;
use greybel_toolchain::ReleaseArchive;
use greyhack_world::PlayerOptions;
use greyscript_intrinsics::{GreyHackInterpreter, ServerConnection};
use tokio::net::TcpStream;

pub struct GameServerProcess {
    child: Child,
    port: u16,
}

impl GameServerProcess {
    pub fn start() -> Self {
        Self::start_with(&["--memory"], Stdio::inherit())
    }

    pub fn start_with(arguments: &[&str], stderr: Stdio) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_greyhack-world-server"))
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .expect("the game server starts");
        let mut line = String::new();

        BufReader::new(child.stdout.as_mut().expect("its output"))
            .read_line(&mut line)
            .expect("it prints its port");

        Self {
            port: line.trim().parse().expect("a port"),
            child,
        }
    }

    pub fn stop(mut self) -> String {
        drop(self.child.stdin.take());

        let mut error = String::new();

        if let Some(stderr) = self.child.stderr.as_mut() {
            std::io::Read::read_to_string(stderr, &mut error).expect("the error output is read");
        }

        let _ = self.child.wait();

        error
    }

    pub async fn connect(&self) -> ServerConnection {
        let stream = TcpStream::connect(("127.0.0.1", self.port))
            .await
            .expect("the game server accepts");

        open_connection(stream).expect("the connection is set up")
    }
}

impl Drop for GameServerProcess {
    fn drop(&mut self) {
        drop(self.child.stdin.take());

        let _ = self.child.wait();
    }
}

pub const IDLE: Duration = Duration::from_secs(2);

pub const EVENT_LIMIT: Duration = Duration::from_secs(60);

/// Query the daemon because connecting to the world server restarts its idle timeout.
pub async fn wait_for_shutdown(world: &WorldService) {
    let client = DaemonClient::connect(world.daemon().0)
        .await
        .expect("connects to the daemon");

    loop {
        let tasks = client.list_tasks().await.expect("lists the daemon's tasks");

        if !tasks
            .iter()
            .any(|task| task.service.is_some() && task.end.is_none())
        {
            return;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub fn create_worlds_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "greyhack-world-server-test-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("the worlds folder is created");

    folder
}

pub async fn start_shared_world(idle_timeout: Duration, worlds: &Path) -> WorldService {
    let port = PortProbe::find();
    let access = DaemonAccess {
        port,
        token_file: std::env::temp_dir().join(format!(
            "greyhack-world-server-test-{}-{port}.token",
            std::process::id()
        )),
    };
    let options = NativeOptions::new(access.clone(), None, Some(create_store(worlds)), "0.0.1");

    tokio::task::spawn_local(async move {
        let _ = NativeDaemon::serve(options).await;
    });

    while DaemonClient::connect(&access).await.is_err() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    WorldService::new(
        access,
        DaemonCommand::new(
            "greybel-daemon-is-running",
            Vec::<String>::new(),
            Duration::ZERO,
        ),
        WorldServerCommand::new(Vec::<String>::new()).with_worlds(Some(worlds.to_owned())),
        idle_timeout,
    )
}

fn create_store(worlds: &Path) -> PathBuf {
    let store = worlds.with_extension("toolchains");
    let version = store.join("0.0.1");
    // A new file each time: macOS can't start an executable overwritten in place.
    let _ = std::fs::remove_dir_all(&store);

    std::fs::create_dir_all(&version).expect("the version's folder is created");

    for program in ReleaseArchive::PROGRAMS {
        let path = ReleaseArchive::resolve_program_path(&version, program);

        std::fs::hard_link(env!("CARGO_BIN_EXE_greyhack-world-server"), &path)
            .or_else(|_| {
                std::fs::copy(env!("CARGO_BIN_EXE_greyhack-world-server"), &path).map(drop)
            })
            .expect("the world server is linked");
    }

    store
}

pub async fn connect(
    world: &WorldService,
    seed: &str,
) -> Result<ServerConnection, WorldServiceFailure> {
    let address = world.resolve_endpoint(seed).await?;
    let stream =
        TcpStream::connect(&address)
            .await
            .map_err(|_| WorldServiceFailure::Unresponsive {
                address: address.clone(),
            })?;

    open_connection(stream).map_err(|_| WorldServiceFailure::Unresponsive { address })
}

pub fn open_connection(stream: TcpStream) -> std::io::Result<ServerConnection> {
    let transport = ClientStream::prepare_tcp(stream, StreamOptions::default())?;
    let connection =
        ServerConnection::open(transport.transport()).map_err(std::io::Error::other)?;

    transport.start().map_err(std::io::Error::other)?;

    Ok(connection)
}

pub async fn run(server: &ServerConnection, code: &str) -> String {
    let (lines, options) = create_snapshot_options();
    let mut program = GreyHackInterpreter::start(
        server,
        &PlayerOptions::default().user,
        options,
        create_inline_provider(code),
    )
    .await
    .expect("the program starts");

    program.run().await.expect("the program runs to its end");

    lines.text()
}
