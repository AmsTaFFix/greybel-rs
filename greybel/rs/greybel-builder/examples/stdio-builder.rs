use std::process::ExitCode;

use clap::Parser;
use greybel_builder::BuilderProgram;

#[derive(Parser)]
struct ExampleBuilder {
    #[command(flatten)]
    program: BuilderProgram,
}

fn main() -> ExitCode {
    ExampleBuilder::parse().program.run()
}
