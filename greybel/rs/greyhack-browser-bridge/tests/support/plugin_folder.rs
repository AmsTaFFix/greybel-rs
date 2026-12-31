#![allow(unsafe_code)]

use std::path::{Path, PathBuf};

use greyhack_browser_bridge::exports::{
    BrowserStartStatus, greyhack_browser_start, greyhack_browser_stop,
};

pub struct PluginFolder {
    path: PathBuf,
}

impl PluginFolder {
    pub fn create(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "greyhack-browser-bridge-{name}-{}",
            std::process::id()
        ));

        let _ = std::fs::remove_dir_all(&path);

        std::fs::create_dir_all(&path).expect("the folder is created");

        Self { path }
    }

    pub fn create_with_renderer(name: &str) -> Self {
        let folder = Self::create(name);
        let renderer = Path::new(env!("CARGO_BIN_EXE_greyhack-browser-renderer"));

        link(
            renderer,
            &folder
                .path
                .join(renderer.file_name().expect("the renderer has a name")),
        );

        folder
    }

    /// Symbolic links would let the sandbox access paths outside the plugin folder.
    #[cfg(feature = "ultralight")]
    pub fn create_with_ultralight() -> Self {
        let folder = Self::create_with_renderer("ultralight");
        let sdk = PathBuf::from(
            std::env::var_os("ULTRALIGHT_SDK").expect("ULTRALIGHT_SDK names the extracted SDK"),
        );

        for entry in std::fs::read_dir(sdk.join("bin")).expect("the SDK has a bin folder") {
            let entry = entry.expect("the SDK's bin folder is readable");

            link(&entry.path(), &folder.path.join(entry.file_name()));
        }

        link(&sdk.join("resources"), &folder.path.join("resources"));

        folder
    }

    pub fn start_browser(&self) -> BrowserStartStatus {
        let text = self.path.to_str().expect("the folder is UTF-8");
        // SAFETY: the text is valid for its length.
        let status = unsafe { greyhack_browser_start(text.as_ptr(), text.len()) };

        greyhack_browser_stop();

        status
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, file: &str, contents: &str) {
        let path = self.path.join(file);

        std::fs::create_dir_all(path.parent().expect("the file has a folder"))
            .expect("the folder is created");
        std::fs::write(path, contents).expect("the file is written");
    }
}

impl Drop for PluginFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Hard-links `source`, a file or folder, to `target`, or copies it if the two are on different volumes.
fn link(source: &Path, target: &Path) {
    if source.is_dir() {
        std::fs::create_dir_all(target).expect("the folder is created");

        for entry in std::fs::read_dir(source).expect("the folder is readable") {
            let entry = entry.expect("the folder entry is readable");

            link(&entry.path(), &target.join(entry.file_name()));
        }
    } else if std::fs::hard_link(source, target).is_err() {
        std::fs::copy(source, target).expect("the file is copied");
    }
}
