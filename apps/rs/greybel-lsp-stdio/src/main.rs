use std::process::ExitCode;

use greybel_lsp_stdio::LanguageServerProgram;
use greybel_toolchain::ToolchainName;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("greybel-lsp {}", ToolchainName::current());

        return ExitCode::SUCCESS;
    }

    LanguageServerProgram.run()
}
