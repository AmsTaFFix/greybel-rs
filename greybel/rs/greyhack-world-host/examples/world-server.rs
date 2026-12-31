use std::process::ExitCode;

use clap::Parser;
use greyhack_world_host::WorldServerProgram;

#[derive(Parser)]
struct ExampleWorldServer {
    #[command(flatten)]
    program: WorldServerProgram,
}

fn main() -> ExitCode {
    ExampleWorldServer::parse().program.run()
}
