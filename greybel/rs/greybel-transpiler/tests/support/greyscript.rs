use greybel_core::Dialect;
use greybel_documents::Uri;
use greybel_transpiler::{
    BeautifyOptions, BuildMode, PathMapping, TranspileOptions, UglifyOptions,
};

use crate::support::{BEAUTIFY_CUSTOM, Fixtures};

pub fn create_fixtures() -> Fixtures {
    Fixtures::new("greyscript")
}

pub fn options(mode: BuildMode) -> TranspileOptions {
    TranspileOptions {
        dialect: Dialect::GreyScript,
        path_mapping: Some(PathMapping {
            local_root: Uri::file(&create_fixtures().path().display().to_string()),
            ingame_directory: String::new(),
        }),
        ..create_fixtures().options(mode)
    }
}

pub fn with_dev_mode(options: TranspileOptions) -> TranspileOptions {
    TranspileOptions {
        dev_mode: true,
        ..options
    }
}

pub fn build_modes() -> [(&'static str, TranspileOptions); 5] {
    let beautify = || options(BuildMode::Beautify(BeautifyOptions::default()));

    [
        ("default", options(BuildMode::Default)),
        (
            "uglify",
            options(BuildMode::Uglify(UglifyOptions::default())),
        ),
        ("beautify", beautify()),
        ("beautify, dev mode", with_dev_mode(beautify())),
        (
            "beautify, dev mode, keep parentheses, 10 spaces",
            with_dev_mode(options(BuildMode::Beautify(BEAUTIFY_CUSTOM))),
        ),
    ]
}
