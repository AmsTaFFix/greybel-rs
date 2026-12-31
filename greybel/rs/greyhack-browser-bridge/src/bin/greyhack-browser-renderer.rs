use std::process::ExitCode;

use clap::Parser;
use greyhack_browser_bridge::RendererProgram;

#[derive(Parser)]
#[command(name = RendererProgram::EXECUTABLE)]
struct GreyhackBrowserRenderer {
    #[command(flatten)]
    program: RendererProgram,
}

fn main() -> ExitCode {
    GreyhackBrowserRenderer::parse().program.run()
}
