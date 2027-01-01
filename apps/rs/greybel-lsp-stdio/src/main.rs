use std::process::ExitCode;

use greybel_lsp_stdio::LanguageServerProgram;
use greybel_toolchain::ToolchainName;
use mimalloc::MiMalloc;

/// Parallel analysis allocates on every thread, which the system allocators of Windows and musl serialize.
#[global_allocator]
static ALLOCATOR: MiMalloc = MiMalloc;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("greybel-lsp {}", ToolchainName::current());

        return ExitCode::SUCCESS;
    }

    LanguageServerProgram.run()
}
