use std::process::ExitCode;

use clap::Parser;
use greybel_daemon_client::HostControl;
use greybel_daemon_server::DaemonProgram;
use greybel_toolchain::ToolchainName;

#[derive(Parser)]
#[command(name = "greybel-daemon", version = ToolchainName::current())]
struct GreybelDaemon {
    #[command(flatten)]
    program: DaemonProgram,
}

fn main() -> ExitCode {
    GreybelDaemon::parse()
        .program
        .run(ToolchainName::current(), &HostControl)
}
