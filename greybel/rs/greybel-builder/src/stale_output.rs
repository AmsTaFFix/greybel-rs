use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::protocol::BuiltFile;

/// Matches only installer scripts with Greybel's header and bundle parts with a current project key.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StaleOutput {
    pub installers: Vec<PathBuf>,
    pub parts: Vec<PathBuf>,
}

impl StaleOutput {
    pub const INSTALLER_MARK: &str = "BUILD_DESTINATION=";
    const INSTALLER_PREFIX: &str = "installer";
    const INSTALLER_SUFFIX: &str = ".src";
    const PART_PREFIX: &str = ".greybel-bundle-";

    pub fn find(folder: &Path, installers: &[BuiltFile], assets: &[BuiltFile]) -> io::Result<Self> {
        Ok(Self {
            installers: Self::find_installers(folder, installers.len())?,
            parts: Self::find_parts(folder, assets)?,
        })
    }

    pub fn remove(&self) -> io::Result<usize> {
        for path in self.installers.iter().chain(&self.parts) {
            std::fs::remove_file(path).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("Can't remove {}: {error}", path.display()),
                )
            })?;
        }

        Ok(self.installers.len() + self.parts.len())
    }

    #[must_use]
    pub fn describe(&self, folder: &Path) -> Option<String> {
        let counts: Vec<String> = [
            (self.installers.len(), "installer script(s)"),
            (self.parts.len(), "bundle part(s)"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| format!("{count} {name}"))
        .collect();

        (!counts.is_empty()).then(|| {
            format!(
                "Removed {} of earlier builds from {}.",
                counts.join(" and "),
                folder.display()
            )
        })
    }

    fn find_installers(folder: &Path, count: usize) -> io::Result<Vec<PathBuf>> {
        let mut paths: Vec<(usize, PathBuf)> = Vec::new();

        for (name, path) in Self::list_files(folder)? {
            let Some(number) = Self::parse_installer_number(&name) else {
                continue;
            };

            if number >= count && Self::is_installer(&path) {
                paths.push((number, path));
            }
        }

        paths.sort();

        Ok(paths.into_iter().map(|(_, path)| path).collect())
    }

    fn find_parts(folder: &Path, assets: &[BuiltFile]) -> io::Result<Vec<PathBuf>> {
        let mut last_parts: BTreeMap<(&str, &str), usize> = BTreeMap::new();

        for asset in assets {
            let (subfolder, name) = asset.path.rsplit_once('/').unwrap_or(("", &asset.path));

            if let Some((key, number)) = Self::parse_part_name(name) {
                let last = last_parts.entry((subfolder, key)).or_default();

                *last = (*last).max(number);
            }
        }

        let mut paths: Vec<(&str, usize, PathBuf)> = Vec::new();

        for ((subfolder, key), last) in last_parts {
            for (name, path) in Self::list_files(&folder.join(subfolder))? {
                if let Some((part_key, number)) = Self::parse_part_name(&name)
                    && part_key == key
                    && number > last
                {
                    paths.push((key, number, path));
                }
            }
        }

        paths.sort();

        Ok(paths.into_iter().map(|(_, _, path)| path).collect())
    }

    fn list_files(folder: &Path) -> io::Result<Vec<(String, PathBuf)>> {
        let describe = |error: io::Error| {
            io::Error::new(
                error.kind(),
                format!("Can't list {}: {error}", folder.display()),
            )
        };
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(describe(error)),
        };
        let mut files = Vec::new();

        for entry in entries {
            let entry = entry.map_err(describe)?;

            if entry.file_type().map_err(describe)?.is_file()
                && let Ok(name) = entry.file_name().into_string()
            {
                files.push((name, entry.path()));
            }
        }

        Ok(files)
    }

    fn is_installer(path: &Path) -> bool {
        std::fs::read_to_string(path).is_ok_and(|code| code.starts_with(Self::INSTALLER_MARK))
    }

    fn parse_installer_number(name: &str) -> Option<usize> {
        Self::parse_number(
            name.strip_prefix(Self::INSTALLER_PREFIX)?
                .strip_suffix(Self::INSTALLER_SUFFIX)?,
        )
    }

    fn parse_part_name(name: &str) -> Option<(&str, usize)> {
        let (key, number) = name.strip_prefix(Self::PART_PREFIX)?.rsplit_once('.')?;

        if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return None;
        }

        Some((key, Self::parse_number(number)?))
    }

    /// Only the digits Greybel writes, so `installer01.src` or `installer+1.src` never match.
    fn parse_number(digits: &str) -> Option<usize> {
        let number: usize = digits.parse().ok()?;

        (number.to_string() == digits).then_some(number)
    }
}
