use std::process::ExitCode;

use clap::Parser;
use greybel_toolchain::ToolchainName;
use greyhack_world_host::WorldServerProgram;

#[derive(Parser)]
#[command(name = "greyhack-world-server", version = ToolchainName::current())]
struct GreyhackWorldServer {
    #[command(flatten)]
    program: WorldServerProgram,
}

fn main() -> ExitCode {
    GreyhackWorldServer::parse().program.run()
}
