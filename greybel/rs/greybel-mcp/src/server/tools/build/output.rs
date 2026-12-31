use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io;
use std::path::{Path, PathBuf};

use greybel_builder::StaleOutput;
use greybel_builder::protocol::BuiltFile;
use greybel_documents::Uri;

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    #[error("Can't write {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{0}")]
    Cleanup(io::Error),
}

pub struct BuildOutput<'a> {
    pub files: &'a [BuiltFile],
    pub installers: &'a [BuiltFile],
    pub source_map_index: Option<&'a BuiltFile>,
    pub size_violations: &'a [String],
    pub ingame_directory: String,
    pub has_auto_compile: bool,
    pub assets: &'a [BuiltFile],
    pub asset_folder: Option<String>,
    pub build_directory: String,
    pub environment: Option<String>,
    pub is_file_list_complete: bool,
}

impl BuildOutput<'_> {
    const INLINE_LIMIT: usize = 20_000;

    pub fn present_without_folder(&self, project: &Uri) -> Result<String, WriteError> {
        let size: usize = self
            .files
            .iter()
            .chain(self.installers)
            .map(|file| file.code.len())
            .sum();

        if size <= Self::INLINE_LIMIT {
            return Ok(self.code());
        }

        let mut hasher = DefaultHasher::new();

        project.to_string().hash(&mut hasher);

        let folder = std::env::temp_dir().join(format!("greybel-build-{:016x}", hasher.finish()));

        Ok(format!(
            "The build has {size} characters, more than the {} returned inline, so it went to a temporary folder; pass \
             `output` to choose the folder.\n{}",
            Self::INLINE_LIMIT,
            self.write_to(&folder)?
        ))
    }

    pub fn write_to(&self, folder: &Path) -> Result<String, WriteError> {
        let mut text = String::new();

        if let Some(file) = self.source_map_index {
            Self::write_file(folder, file)?;
        }

        for file in self.files.iter().chain(self.installers).chain(self.assets) {
            Self::write_file(folder, file)?;
        }

        for file in self.files {
            let _ = writeln!(
                text,
                "Wrote {} ({} of 160,000 characters).",
                folder.join(&file.path).display(),
                Self::count_characters(file)
            );
        }

        text.push_str(&self.describe_installers(folder));

        let stale =
            StaleOutput::find(folder, self.installers, self.assets).map_err(WriteError::Cleanup)?;

        stale.remove().map_err(WriteError::Cleanup)?;

        if let Some(line) = stale.describe(folder) {
            let _ = writeln!(text, "{line}");
        }

        Ok(text)
    }

    fn write_file(folder: &Path, file: &BuiltFile) -> Result<(), WriteError> {
        let path = folder.join(&file.path);

        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, &file.code))
            .map_err(|source| WriteError::Io { path, source })
    }

    fn describe_installers(&self, folder: &Path) -> String {
        let Some(largest) = self.installers.iter().map(Self::count_characters).max() else {
            return String::new();
        };

        if self.is_file_list_complete {
            let mut text = String::new();

            for file in self.installers {
                let _ = writeln!(
                    text,
                    "Wrote {} ({} of 160,000 characters).",
                    folder.join(&file.path).display(),
                    Self::count_characters(file)
                );
            }

            return text;
        }

        let first = &self.installers[0].path;
        let names = match self.installers.last() {
            Some(last) if self.installers.len() > 1 => format!("{first} to {}", last.path),
            _ => first.clone(),
        };

        format!(
            "Wrote {} installer script(s) to {} ({names}), the largest {largest} of 160,000 characters.\n",
            self.installers.len(),
            folder.display()
        )
    }

    fn count_characters(file: &BuiltFile) -> usize {
        file.code.encode_utf16().count()
    }

    pub fn destination_note(&self) -> String {
        if self.has_auto_compile {
            format!(
                "In-game folder: {} (a generated resource folder for auto-compile). `import_code` paths use it, and `import_into_game` of the output folder puts the built files there; local output files retain their relative paths.\n",
                self.ingame_directory
            )
        } else {
            format!(
                "In-game folder: {}. `import_code` paths use it, and `import_into_game` of the output folder puts the built files there.\n",
                self.ingame_directory
            )
        }
    }

    pub fn asset_note(&self) -> String {
        let Some(folder) = &self.asset_folder else {
            return String::new();
        };
        let total: usize = self.assets.iter().map(Self::count_characters).sum();
        let mut text = format!(
            "Assets: {} file(s), {total} characters, copied unchanged to {folder}/, with paths relative to the \
             project.",
            self.assets.len()
        );

        if let Some(asset) = self.assets.first() {
            let path = self.find_project_path(asset, folder);

            let _ = write!(
                text,
                " For example {path} is {folder}/{path}, read with `File(#envar ASSET_FOLDER + \"{path}\")`."
            );
        }

        if self.is_file_list_complete {
            for asset in self.assets {
                let _ = write!(
                    text,
                    "\n  {} ({} of 160,000 characters)",
                    self.find_project_path(asset, folder),
                    Self::count_characters(asset)
                );
            }
        } else if let Some(largest) = self
            .assets
            .iter()
            .max_by_key(|asset| Self::count_characters(asset))
        {
            let _ = write!(
                text,
                " The largest is {} with {} of 160,000 characters; `list_files` lists them all.",
                self.find_project_path(largest, folder),
                Self::count_characters(largest)
            );
        }

        text.push('\n');

        text
    }

    fn find_project_path<'b>(&self, asset: &'b BuiltFile, folder: &str) -> &'b str {
        let prefix = format!("{folder}/");
        let below_build = format!("{}/", self.build_directory.trim_end_matches('/'));
        let ingame_prefix = prefix
            .strip_prefix(&below_build)
            .unwrap_or(prefix.trim_start_matches('/'));

        asset
            .path
            .strip_prefix(ingame_prefix)
            .unwrap_or(&asset.path)
    }

    pub fn size_warnings(&self) -> String {
        let mut text = String::new();

        for violation in self.size_violations {
            let _ = writeln!(text, "Warning: {violation} Import or deploy fails for it.");
        }

        text
    }

    pub fn code(&self) -> String {
        let mut text = String::new();

        for file in self.files.iter().chain(self.installers) {
            let _ = writeln!(
                text,
                "--- {} ({} of 160,000 characters)\n{}\n",
                file.path,
                Self::count_characters(file),
                file.code
            );
        }

        text
    }
}
