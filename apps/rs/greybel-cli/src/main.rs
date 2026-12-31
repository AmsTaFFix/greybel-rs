mod arguments;
mod command;
mod report;
mod terminal;
mod update;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod update_check;
}

use std::process::ExitCode;

use clap::Parser;
use command::{Cli, CommandRuntime};

fn main() -> ExitCode {
    let cli = Cli::parse_from(arguments::CommandLine::from_env().into_long_names());

    match CommandRuntime::new() {
        Ok(runtime) => cli.run(&runtime),
        Err(error) => {
            eprintln!("greybel can't start its runtime: {error}");

            ExitCode::FAILURE
        }
    }
}
