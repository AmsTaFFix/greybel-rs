pub mod package_json;
pub mod vscode_settings;

use std::path::{Path, PathBuf};

pub fn resolve_greybel_vs_folder() -> PathBuf {
    Path::new(env!("APPS_TS")).join("greybel-vs")
}

pub fn assert_up_to_date(path: &Path, text: &str) {
    if std::env::var_os("UPDATE_TS").is_some() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
        std::fs::write(path, text).expect("the file is written");
    }

    let current = std::fs::read_to_string(path).unwrap_or_default();

    assert!(
        current == text,
        "{} is out of date; run `UPDATE_TS=1 cargo test -p greybel-vs-assets`",
        path.display()
    );
}
