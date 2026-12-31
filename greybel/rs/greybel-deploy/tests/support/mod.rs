#![allow(dead_code)]

pub mod deploy;

use greybel_bundler::{AutoCompile, Build, BuildOptions, BuildOutput, Result};
use greybel_core::{Dialect, ParserOptions};
use greybel_documents::Uri;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::TranspileOptions;

pub const MAIN: &str = "/project/src/main.src";

pub fn create_project() -> MemoryProvider {
    [
        (
            MAIN,
            "#include \"lib/util.src\"\nimport_code(\"lib/tool.src\")\nprint util\n",
        ),
        ("/project/src/lib/util.src", "util = \"x\"\n"),
        ("/project/src/lib/tool.src", "print \"tool\"\n"),
    ]
    .into_iter()
    .collect()
}

pub fn create_options() -> BuildOptions {
    BuildOptions {
        transpile: TranspileOptions {
            dialect: Dialect::GreyScript,
            ..TranspileOptions::default()
        },
        ..BuildOptions::default()
    }
}

pub fn create_auto_compile_options(allow_import: bool) -> BuildOptions {
    BuildOptions {
        auto_compile: Some(AutoCompile { allow_import }),
        ..create_options()
    }
}

pub fn build_with_provider(
    options: BuildOptions,
    provider: &MemoryProvider,
    entries: &[&str],
) -> Result<BuildOutput> {
    let entries: Vec<Uri> = entries
        .iter()
        .map(|path| MemoryProvider::create_uri(path))
        .collect();

    Build::new(options, &mut fastrand::Rng::with_seed(7), &entries).run(&entries, provider)
}

pub fn build(options: BuildOptions) -> BuildOutput {
    build_with_provider(options, &create_project(), &[MAIN]).expect("builds")
}

pub fn parse_errors(code: &str) -> Option<String> {
    greybel_core::Ast::parse(code, ParserOptions::new(Dialect::GreyScript))
        .err()
        .map(|error| error.to_string())
}
