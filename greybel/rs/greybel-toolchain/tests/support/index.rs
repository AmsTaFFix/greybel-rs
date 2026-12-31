use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use greybel_toolchain::ToolchainStore;

pub struct ToolchainIndexFile {
    path: PathBuf,
}

impl ToolchainIndexFile {
    pub fn from_store(store: &ToolchainStore) -> Self {
        Self {
            path: store.folder().join("toolchains.json"),
        }
    }

    pub fn write_hour_old_index(&self, versions: &[&str]) {
        let hour_ago = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("after the epoch")
            .as_secs()
            - 3600;
        let records: Vec<String> = versions
            .iter()
            .map(|version| format!(r#""{version}":{{"lastUse":{hour_ago}}}"#))
            .collect();

        std::fs::write(
            &self.path,
            format!(r#"{{"toolchains":{{{}}}}}"#, records.join(",")),
        )
        .expect("writes toolchains.json");
    }
}
