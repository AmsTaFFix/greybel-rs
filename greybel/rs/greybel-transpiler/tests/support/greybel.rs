use std::path::Path;

use greybel_documents_fs_provider::FsProvider;
use greybel_transpiler::{
    BeautifyOptions, BuildMode, TranspileError, TranspileOptions, Transpiler, UglifyOptions,
};

use crate::support::{BEAUTIFY_CUSTOM, Fixtures};

pub fn create_fixtures() -> Fixtures {
    Fixtures::new("greybel")
}

pub fn options(mode: BuildMode) -> TranspileOptions {
    create_fixtures().options(mode)
}

pub fn build_modes() -> [(&'static str, TranspileOptions); 4] {
    let custom_options = TranspileOptions {
        dev_mode: true,
        ..options(BuildMode::Beautify(BEAUTIFY_CUSTOM))
    };

    [
        ("default", options(BuildMode::Default)),
        (
            "uglify",
            options(BuildMode::Uglify(UglifyOptions::default())),
        ),
        (
            "beautify",
            options(BuildMode::Beautify(BeautifyOptions::default())),
        ),
        (
            "beautify, dev mode, keep parentheses, 10 spaces",
            custom_options,
        ),
    ]
}

pub fn transpile_project(
    path: &Path,
    options: &TranspileOptions,
) -> Result<String, TranspileError> {
    Transpiler::new(options)
        .transpile_project(&FsProvider::create_uri(path), &FsProvider::default())
        .map(|outputs| create_fixtures().format_outputs(&outputs))
}
