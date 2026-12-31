use std::collections::BTreeMap;

use greybel_documents::{AsyncResourceProvider, FilePattern, PathResolution, Uri};

use crate::destination::Destination;
use crate::game_text::GameText;
use crate::output::BuildOutput;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetSelection {
    pub files: Vec<String>,
    pub exclude: Vec<String>,
    pub ingame_folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetFile {
    pub source: Uri,
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetBundle {
    pub ingame_folder: String,
    /// Prevents projects sharing `ingame_folder` from overwriting each other's asset records and bundle parts.
    pub project_key: String,
    pub files: Vec<AssetFile>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AssetError {
    #[error("The asset pattern `{0}` matches no file.")]
    UnmatchedPattern(String),
    #[error("The asset pattern `{0}` is not a valid glob.")]
    InvalidPattern(String),
    #[error("The asset {0} can't be read as text: {1}")]
    Unreadable(String, String),
    #[error(
        "The asset {path} has {characters} characters; Grey Hack saves at most {} per file.",
        BuildOutput::GAME_FILE_LIMIT
    )]
    SizeOverLimit { path: String, characters: usize },
    #[error(
        "The asset {0} has the name of a Greybel asset record ({prefix}…); rename the asset.",
        prefix = AssetBundle::RECORD_PREFIX
    )]
    ReservedName(String),
    #[error(
        "The asset {0} has the name of a build.assets.bundle file ({prefix}…); rename the asset.",
        prefix = AssetBundle::PART_PREFIX
    )]
    ReservedBundleName(String),
    #[error(
        "{0} doesn't start with the mark of a module that build.assets.bundle generated; move the file or change `module`."
    )]
    UnmarkedModule(String),
    #[error(
        "The asset {asset} and the build file {build_file} would both be {ingame_path} in the game."
    )]
    Collision {
        asset: String,
        build_file: String,
        ingame_path: String,
    },
}

impl AssetSelection {
    pub async fn collect(
        &self,
        root: &Uri,
        provider: &impl AsyncResourceProvider,
    ) -> Result<AssetBundle, AssetError> {
        let exclusions = self
            .exclude
            .iter()
            .map(|pattern| {
                FilePattern::new(pattern, None)
                    .ok_or_else(|| AssetError::InvalidPattern(pattern.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut sources = BTreeMap::new();

        for pattern in &self.files {
            if FilePattern::new(pattern, None).is_none() {
                return Err(AssetError::InvalidPattern(pattern.clone()));
            }

            let matches = provider
                .find_files(root, pattern, None)
                .await
                .map_err(|error| AssetError::Unreadable(pattern.clone(), error.to_string()))?;
            let mut has_match = false;

            for source in matches {
                let Some(path) = PathResolution::strip_folder(root, &source)
                    .filter(|path| !path.is_empty())
                    .map(str::to_owned)
                else {
                    continue;
                };

                if exclusions
                    .iter()
                    .any(|exclusion| exclusion.includes_file(&path))
                {
                    continue;
                }

                if path.starts_with(AssetBundle::RECORD_PREFIX) {
                    return Err(AssetError::ReservedName(path));
                }

                if path.starts_with(AssetBundle::PART_PREFIX) {
                    return Err(AssetError::ReservedBundleName(path));
                }

                has_match = true;
                sources.insert(path, source);
            }

            if !has_match {
                return Err(AssetError::UnmatchedPattern(pattern.clone()));
            }
        }

        let mut files = Vec::with_capacity(sources.len());

        for (path, source) in sources {
            let content = provider
                .read(&source)
                .await
                .map_err(|error| AssetError::Unreadable(path.clone(), error.to_string()))?
                .ok_or_else(|| {
                    AssetError::Unreadable(path.clone(), "the file is missing".to_owned())
                })?;
            let characters = GameText(&content).len();

            if characters > BuildOutput::GAME_FILE_LIMIT {
                return Err(AssetError::SizeOverLimit { path, characters });
            }

            files.push(AssetFile {
                source,
                path,
                content,
            });
        }

        Ok(AssetBundle {
            ingame_folder: self.ingame_folder.trim_end_matches('/').to_owned(),
            project_key: AssetBundle::create_project_key(root),
            files,
        })
    }
}

impl AssetBundle {
    pub const PART_PREFIX: &str = ".greybel-bundle-";
    pub const RECORD_PREFIX: &str = ".greybel-assets-";

    #[must_use]
    pub fn create_project_key(project_folder: &Uri) -> String {
        Destination::hash_folder(project_folder)
    }

    #[must_use]
    pub fn record_name(&self) -> String {
        format!("{}{}", Self::RECORD_PREFIX, self.project_key)
    }

    /// The bundle part `number`, counted from 1, of `build.assets.bundle`.
    #[must_use]
    pub fn part_name(&self, number: usize) -> String {
        format!("{}{}.{number}", Self::PART_PREFIX, self.project_key)
    }

    #[must_use]
    pub fn ingame_path(&self, file: &AssetFile) -> String {
        format!("{}/{}", self.ingame_folder, file.path)
    }

    pub fn check_collisions(&self, output: &BuildOutput) -> Result<(), AssetError> {
        for file in &self.files {
            let ingame_path = self.ingame_path(file);

            if let Some(build_file) = output
                .files
                .iter()
                .find(|build_file| output.ingame_path(build_file) == ingame_path)
            {
                return Err(AssetError::Collision {
                    asset: file.path.clone(),
                    build_file: build_file.path.clone(),
                    ingame_path,
                });
            }
        }

        Ok(())
    }

    #[must_use]
    pub fn output_path(&self, file: &AssetFile, ingame_directory: &str) -> String {
        let ingame_path = self.ingame_path(file);
        let directory = format!("{}/", ingame_directory.trim_end_matches('/'));

        ingame_path
            .strip_prefix(&directory)
            .unwrap_or_else(|| ingame_path.trim_start_matches('/'))
            .to_owned()
    }
}

impl AssetBundle {
    const MISPLACEMENT_LIMIT: usize = 5;

    #[must_use]
    pub fn find_misplacements(&self, missing_paths: &[String]) -> Vec<String> {
        missing_paths
            .iter()
            .filter_map(|absent_path| {
                let name = absent_path.rsplit('/').next()?;

                self.files
                    .iter()
                    .map(|file| self.ingame_path(file))
                    .find(|ingame_path| {
                        ingame_path.rsplit('/').next() == Some(name) && ingame_path != absent_path
                    })
                    .map(|ingame_path| {
                        format!("File(\"{absent_path}\") found no file; the asset {name} is at {ingame_path}.")
                    })
            })
            .take(Self::MISPLACEMENT_LIMIT)
            .collect()
    }
}
