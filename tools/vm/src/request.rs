use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// What a guest script reads, written as JSON into the shared folder since `prlctl exec` passes arguments through
/// two shells.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GuestRequest {
    pub repository: String,
    pub log: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync: Option<SyncRequest>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    /// Repository-relative folder the command runs in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    /// Repository-relative files and folders to scan.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toolchain: Option<ToolchainSelection>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
}

impl GuestRequest {
    pub fn write(&self, path: &Path) -> Result<()> {
        fs::write(path, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("can't write {}", path.display()))
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest {
    /// Absent when the guest has the snapshot already.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle: Option<String>,
    pub reference: String,
    pub commit: String,
}

/// Versions the repository decides, so provisioning installs what the host uses.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainSelection {
    pub pnpm: String,
    pub wasm_bindgen: String,
    /// `tools.toml`'s crates and their versions.
    pub cargo: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuestStage {
    Sync,
    Command,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestStatus {
    pub stage: GuestStage,
    pub code: i32,
}

impl GuestStatus {
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("the guest wrote no status to {}", path.display()))?;

        serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .with_context(|| format!("{} is invalid", path.display()))
    }
}
