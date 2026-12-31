use std::process::ExitCode;

use clap::Parser;
use greybel_runtime::{RuntimeProgram, RuntimeServiceContainer};
use greybel_toolchain::ToolchainName;
use greyhack_terminal_text::Renderer;

#[derive(Parser)]
#[command(name = "greybel-runtime", version = ToolchainName::current())]
struct GreybelRuntime {
    #[command(flatten)]
    program: RuntimeProgram,
}

fn main() -> ExitCode {
    GreybelRuntime::parse()
        .program
        .run(
            RuntimeServiceContainer::default().with_attachment(|transport| {
                drop(tokio::task::spawn_local(Renderer::new(transport)?.serve()));

                Ok(())
            }),
        )
}
