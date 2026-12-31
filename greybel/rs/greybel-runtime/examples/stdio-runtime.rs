use std::process::ExitCode;
use std::rc::Rc;

use clap::Parser;
use greybel_runtime::{RuntimeProgram, RuntimeServiceContainer};
use greybel_test_support::world::local::LocalWorldFactory;

#[derive(Parser)]
struct ExampleRuntime {
    #[command(flatten)]
    program: RuntimeProgram,
}

fn main() -> ExitCode {
    ExampleRuntime::parse()
        .program
        .run(RuntimeServiceContainer::default().with_worlds(Rc::new(LocalWorldFactory)))
}
