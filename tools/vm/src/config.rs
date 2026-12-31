use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

pub const CONFIG_FILE: &str = "vm.local.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VmConfig {
    pub machines: BTreeMap<String, MachineConfig>,
}

impl VmConfig {
    pub fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| {
            format!(
                "{} is missing; copy tools/vm/vm.example.toml there and fill in the machine",
                path.display()
            )
        })?;

        Self::parse(&text).with_context(|| format!("{} is invalid", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    pub fn machine(&self, name: &str) -> Result<&MachineConfig> {
        self.machines.get(name).with_context(|| {
            let names: Vec<&str> = self.machines.keys().map(String::as_str).collect();

            format!("no machine `{name}`; configured: {}", names.join(", "))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Parallels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuestSystem {
    Windows,
    Linux,
}

impl GuestSystem {
    pub fn script_folder(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }

    pub fn script_extension(self) -> &'static str {
        match self {
            Self::Windows => "ps1",
            Self::Linux => "sh",
        }
    }

    pub fn path_separator(self) -> char {
        match self {
            Self::Windows => '\\',
            Self::Linux => '/',
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineConfig {
    pub provider: Provider,
    pub system: GuestSystem,
    /// The provider's identifier of the machine, such as a Parallels UUID or name.
    pub id: String,
    /// The guest's clone of the repository, on its own disk.
    pub repository: String,
    /// The account Linux guests run commands as; `prlctl exec` runs them as root.
    pub user: Option<String>,
    /// `prlctl` when it isn't on `PATH`.
    pub prlctl: Option<PathBuf>,
    /// Variables the guest's commands get, such as `GREY_HACK_PATH` for the game tests.
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
}

/// A host folder the guest sees under another path.
#[derive(Debug)]
pub struct ShareMapping {
    pub host: PathBuf,
    pub guest: String,
    pub separator: char,
}

impl ShareMapping {
    /// The guest path of a host path inside the shared folder.
    pub fn to_guest_path(&self, path: &Path) -> Result<String> {
        let Ok(relative) = path.strip_prefix(&self.host) else {
            bail!(
                "{} is outside the shared folder {}",
                path.display(),
                self.host.display()
            );
        };
        let separator = self.separator.to_string();
        let segments: Vec<String> = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect();
        let root = self.guest.trim_end_matches(['\\', '/']);

        Ok(format!("{root}{separator}{}", segments.join(&separator)))
    }
}
