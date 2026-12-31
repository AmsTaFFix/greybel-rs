use std::process::ExitCode;

use clap::Parser;
use greybel_doctor::DoctorProgram;
use greybel_toolchain::ToolchainName;

#[derive(Parser)]
#[command(name = "greybel-doctor", version = ToolchainName::current())]
struct GreybelDoctor {
    #[command(flatten)]
    program: DoctorProgram,
}

fn main() -> ExitCode {
    GreybelDoctor::parse().program.run(ToolchainName::current())
}
