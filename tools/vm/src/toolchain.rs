use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::request::ToolchainSelection;

const PACKAGE_MANIFEST: &str = "apps/ts/package.json";
const CARGO_LOCK: &str = "greybel/rs/Cargo.lock";
const TOOLS: &str = "tools.toml";

impl ToolchainSelection {
    pub fn read(root: &Path) -> Result<Self> {
        let manifest = Self::read_file(root, PACKAGE_MANIFEST)?;
        let lock = Self::read_file(root, CARGO_LOCK)?;
        let tools = Self::read_file(root, TOOLS)?;

        Ok(Self {
            pnpm: Self::parse_package_manager(&manifest)
                .with_context(|| format!("{PACKAGE_MANIFEST} names no pnpm version"))?,
            wasm_bindgen: Self::parse_locked_version(&lock, "wasm-bindgen")
                .with_context(|| format!("{CARGO_LOCK} has no wasm-bindgen"))?,
            cargo: Self::parse_cargo_tools(&tools)
                .with_context(|| format!("{TOOLS} has no [cargo] table of versions"))?,
        })
    }

    /// The version of `"packageManager": "pnpm@<version>"`.
    pub fn parse_package_manager(manifest: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(manifest).ok()?;

        value
            .get("packageManager")?
            .as_str()?
            .strip_prefix("pnpm@")
            .map(str::to_owned)
    }

    pub fn parse_locked_version(lock: &str, package: &str) -> Option<String> {
        let value: toml::Table = toml::from_str(lock).ok()?;

        value.get("package")?.as_array()?.iter().find_map(|entry| {
            let entry = entry.as_table()?;

            (entry.get("name")?.as_str()? == package)
                .then(|| entry.get("version")?.as_str().map(str::to_owned))?
        })
    }

    pub fn parse_cargo_tools(tools: &str) -> Option<BTreeMap<String, String>> {
        let value: toml::Table = toml::from_str(tools).ok()?;

        value
            .get("cargo")?
            .as_table()?
            .iter()
            .map(|(name, version)| Some((name.clone(), version.as_str()?.to_owned())))
            .collect()
    }

    fn read_file(root: &Path, path: &str) -> Result<String> {
        fs::read_to_string(root.join(path)).with_context(|| format!("can't read {path}"))
    }
}
