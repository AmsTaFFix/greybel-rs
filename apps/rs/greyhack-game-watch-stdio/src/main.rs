use std::process::ExitCode;

use clap::Parser;
use greybel_toolchain::ToolchainName;
use greyhack_game_watch::GameWatchProgram;

#[derive(Parser)]
#[command(name = "greyhack-game-watch", version = ToolchainName::current())]
struct GreyhackGameWatch {
    #[command(flatten)]
    program: GameWatchProgram,
}

fn main() -> ExitCode {
    GreyhackGameWatch::parse().program.run()
}
