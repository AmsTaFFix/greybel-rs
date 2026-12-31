mod assets;
#[cfg(feature = "builder")]
mod builder;
mod pack;
#[cfg(feature = "runtime")]
mod runtime;

use std::collections::BTreeMap;

use greybel_documents::Uri;
#[cfg(feature = "runtime")]
pub use runtime::LaunchTarget;

use crate::manifest::{Manifest, ManifestPathError, ProfileError, VariableSettings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: Option<Uri>,
    pub folder: Uri,
    pub manifest: Manifest,
    pub build_variables: BTreeMap<String, String>,
    pub run_variables: BTreeMap<String, String>,
}

pub struct OpenOptions<'a, R> {
    pub folder: &'a Uri,
    pub profile: Option<&'a str>,
    pub read: R,
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{uri}: {error}")]
    Invalid {
        uri: String,
        #[source]
        error: typecast_json::Error,
    },
    #[error("{uri}: {error}")]
    Profile {
        uri: String,
        #[source]
        error: ProfileError,
    },
    #[error("{uri}: {error}")]
    Path {
        uri: String,
        #[source]
        error: ManifestPathError,
    },
}

impl Project {
    pub const FILE_NAME: &str = "greybel.json";

    #[must_use]
    pub fn find_manifest_locations(uri: &Uri) -> Vec<Uri> {
        let mut locations = Vec::new();
        let mut folder = uri.dirname().ok();

        while let Some(current) = folder {
            if let Ok(location) = current.join_path(&[Self::FILE_NAME]) {
                locations.push(location);
            }

            folder = current.dirname().ok().filter(|parent| *parent != current);
        }

        locations
    }

    pub fn open<R: FnMut(&Uri) -> Option<String>>(
        document: &Uri,
        mut options: OpenOptions<'_, R>,
    ) -> Result<Self, ProjectError> {
        let (root, manifest) = Self::discover(document, &mut options.read)?;
        let mut project = Self::without_variables(root, options.folder, manifest);

        if let Some(name) = options.profile {
            project.manifest =
                project
                    .manifest
                    .with_profile(name)
                    .map_err(|error| ProjectError::Profile {
                        uri: project.location(),
                        error,
                    })?;
        }

        project.resolve_variables(&mut options.read);

        Ok(project)
    }

    #[must_use]
    pub fn from_manifest(
        location: &Uri,
        manifest: Manifest,
        mut read: impl FnMut(&Uri) -> Option<String>,
    ) -> Self {
        let folder = location.dirname().unwrap_or_else(|_| location.clone());
        let mut project = Self::without_variables(Some(folder.clone()), &folder, manifest);

        project.resolve_variables(&mut read);

        project
    }

    fn resolve_variables(&mut self, read: &mut impl FnMut(&Uri) -> Option<String>) {
        self.build_variables = self.read_variables(&self.manifest.build.variables, read);
        self.run_variables = self.read_variables(&self.manifest.run.variables, read);
        self.insert_asset_variable();
    }

    fn without_variables(root: Option<Uri>, folder: &Uri, manifest: Manifest) -> Self {
        Self {
            folder: root.clone().unwrap_or_else(|| folder.clone()),
            root,
            manifest,
            build_variables: BTreeMap::new(),
            run_variables: BTreeMap::new(),
        }
    }

    fn discover(
        document: &Uri,
        read: &mut impl FnMut(&Uri) -> Option<String>,
    ) -> Result<(Option<Uri>, Manifest), ProjectError> {
        for location in Self::find_manifest_locations(document) {
            let Some(text) = read(&location) else {
                continue;
            };
            let manifest = Manifest::parse(&text).map_err(|error| ProjectError::Invalid {
                uri: location.to_string(),
                error,
            })?;

            manifest
                .validate_profiles()
                .map_err(|error| ProjectError::Profile {
                    uri: location.to_string(),
                    error,
                })?;
            manifest
                .validate_paths()
                .map_err(|error| ProjectError::Path {
                    uri: location.to_string(),
                    error,
                })?;

            return Ok((location.dirname().ok(), manifest));
        }

        Ok((None, Manifest::default()))
    }

    fn read_variables(
        &self,
        variables: &VariableSettings,
        read: &mut impl FnMut(&Uri) -> Option<String>,
    ) -> BTreeMap<String, String> {
        let contents: Vec<Option<String>> = variables
            .files
            .iter()
            .map(|file| self.resolve(file).and_then(|uri| read(&uri)))
            .collect();

        variables.resolve(contents.iter().map(Option::as_deref))
    }

    fn location(&self) -> String {
        self.root
            .as_ref()
            .and_then(|root| root.join_path(&[Self::FILE_NAME]).ok())
            .map_or_else(
                || "the defaults (no greybel.json)".to_owned(),
                |uri| uri.to_string(),
            )
    }

    #[must_use]
    pub fn resolve(&self, path: &str) -> Option<Uri> {
        self.folder.resolve_path(&[path]).ok()
    }

    #[must_use]
    pub fn output(&self) -> Option<Uri> {
        self.resolve(&self.manifest.build.output)
    }

    #[must_use]
    pub fn entries(&self) -> Vec<Uri> {
        self.manifest
            .entries
            .iter()
            .filter_map(|entry| self.resolve(entry))
            .collect()
    }
}
