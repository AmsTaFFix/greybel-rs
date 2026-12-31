use std::process::ExitCode;

use clap::Parser;
use greybel_builder::BuilderProgram;
use greybel_toolchain::ToolchainName;

#[derive(Parser)]
#[command(name = "greybel-builder", version = ToolchainName::current())]
struct GreybelBuilder {
    #[command(flatten)]
    program: BuilderProgram,
}

fn main() -> ExitCode {
    GreybelBuilder::parse().program.run()
}
