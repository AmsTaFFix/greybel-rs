use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::Path;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{BuildMode, OpenOptions, Project};
use schemars::JsonSchema;
use serde::Deserialize;

use super::RequestError;

/// Transpiled-code output mode, spelled as in `greybel.json`; lower case also works.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub(crate) enum OutputMode {
    /// The original formatting without comments.
    #[serde(alias = "default")]
    Default,
    /// Minified.
    #[serde(alias = "uglify")]
    Uglify,
    /// Formatted.
    #[serde(alias = "beautify")]
    Beautify,
}

impl From<OutputMode> for BuildMode {
    fn from(mode: OutputMode) -> Self {
        match mode {
            OutputMode::Default => Self::Default,
            OutputMode::Uglify => Self::Uglify,
            OutputMode::Beautify => Self::Beautify,
        }
    }
}

/// A Greybel feature a run or the message hook enables, spelled as in `greybel.json`.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Feature {
    /// Greybel's terminal extension.
    TerminalExtension,
}

impl From<Feature> for greybel_project::Feature {
    fn from(feature: Feature) -> Self {
        match feature {
            Feature::TerminalExtension => Self::TerminalExtension,
        }
    }
}

impl From<Feature> for greyhack_setup::Feature {
    fn from(feature: Feature) -> Self {
        match feature {
            Feature::TerminalExtension => Self::TerminalExtension,
        }
    }
}

#[derive(Clone)]
pub(crate) struct RequestProject(Project);

impl RequestProject {
    pub fn resolve_folder_name(project: &str) -> String {
        let path = Path::new(project);
        let folder = if path.is_dir() {
            path.to_owned()
        } else {
            path.parent().map(Path::to_owned).unwrap_or_default()
        };
        let folder = std::fs::canonicalize(&folder).unwrap_or(folder);

        folder.file_name().map_or_else(
            || "project".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    pub fn open(uri: &Uri, profile: Option<&str>) -> Result<Self, RequestError> {
        let options = OpenOptions {
            folder: &FsProvider::read_current_folder(),
            profile,
            read: FsProvider::text,
        };

        Ok(Self(Project::open(uri, options)?))
    }

    pub fn describe_variables(
        variables: &BTreeMap<String, String>,
        purpose: &str,
    ) -> Option<String> {
        if variables.is_empty() {
            return None;
        }

        let values: Vec<String> = variables
            .iter()
            .map(|(name, value)| format!("{name} = {value:?}"))
            .collect();

        Some(format!(
            "Environment ({purpose} values of #envar and #if): {}.",
            values.join("; ")
        ))
    }

    pub fn set_output_mode(&mut self, mode: Option<OutputMode>) {
        if let Some(mode) = mode {
            self.0.manifest.build.mode = mode.into();
        }
    }

    pub fn select_assets(
        &mut self,
        (entry, memory): &(Uri, BTreeMap<Uri, String>),
        include_assets: bool,
    ) {
        if memory.contains_key(entry) && !include_assets {
            self.0.manifest.build.assets.files.clear();
            self.0.manifest.build.pack.clear();
        }
    }

    pub fn set_run(&mut self, seed: Option<String>, params: Option<Vec<String>>) {
        let run = &mut self.0.manifest.run;

        if let Some(seed) = seed {
            run.seed = seed;
        }

        if let Some(params) = params {
            run.params = params;
        }
    }

    pub fn set_features(&mut self, features: Option<Vec<Feature>>) {
        if let Some(features) = features {
            self.0.manifest.run.features = features.into_iter().map(Into::into).collect();
        }
    }
}

impl Deref for RequestProject {
    type Target = Project;

    fn deref(&self) -> &Project {
        &self.0
    }
}

impl DerefMut for RequestProject {
    fn deref_mut(&mut self) -> &mut Project {
        &mut self.0
    }
}
