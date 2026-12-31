use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use greybel_daemon_client::HostControl;
use greybel_daemon_server::DaemonProgram;

#[derive(Parser)]
struct ExampleDaemon {
    #[command(flatten)]
    program: DaemonProgram,
    /// Appends each serving daemon's process id so tests can count starts.
    #[arg(
        long,
        value_name = "FILE",
        env = "GREYBEL_TEST_SPAWN_LOG",
        global = true
    )]
    spawn_log: Option<PathBuf>,
}

impl ExampleDaemon {
    const ACTIONS: [&str; 3] = ["start", "stop", "toolchain"];

    fn record_spawn(&self) {
        let is_serve = !std::env::args().any(|argument| Self::ACTIONS.contains(&argument.as_str()));

        if let Some(path) = self.spawn_log.as_ref().filter(|_| is_serve) {
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .and_then(|mut file| writeln!(file, "{}", std::process::id()));
        }
    }
}

fn main() -> ExitCode {
    let daemon = ExampleDaemon::parse();

    daemon.record_spawn();

    daemon.program.run("0.0.1", &HostControl)
}
