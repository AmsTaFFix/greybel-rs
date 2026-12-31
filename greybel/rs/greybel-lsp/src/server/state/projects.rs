use std::collections::{BTreeMap, HashMap};

use greybel_documents::{PathResolution, Uri};
use greybel_project::{Manifest, Project};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::settings::LanguageServerSettings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::server) struct ProjectSettings {
    pub(in crate::server) folder: Uri,
    pub(in crate::server) output: Option<Uri>,
    pub(in crate::server) settings: LanguageServerSettings,
    resolution: PathResolution,
    manifest: Manifest,
    pub(in crate::server) build_variables: BTreeMap<String, String>,
    /// The variable files the manifest names, read through the client.
    variable_files: Vec<Uri>,
    pub(in crate::server) entries: Vec<Uri>,
}

impl ProjectSettings {
    fn new(location: &Uri, manifest: Manifest, contents: &FxHashMap<Uri, Option<String>>) -> Self {
        let mut variable_files = Vec::new();
        let project = Project::from_manifest(location, manifest.clone(), |uri| {
            variable_files.push(uri.clone());

            contents.get(uri).cloned().flatten()
        });
        let settings = LanguageServerSettings {
            source: manifest.source.clone(),
            ..LanguageServerSettings::default()
        };
        let resolution = settings.create_resolution(std::slice::from_ref(&project.folder));
        let entries = project.entries();

        Self {
            output: project.output(),
            folder: project.folder,
            settings,
            resolution,
            manifest,
            build_variables: project.build_variables,
            variable_files,
            entries,
        }
    }

    pub(in crate::server) fn contains_output(&self, uri: &Uri) -> bool {
        self.output.as_ref().is_some_and(|output| {
            !PathResolution::contains(output, &self.folder) && PathResolution::contains(output, uri)
        })
    }

    pub(in crate::server) fn create_environment(&self) -> HashMap<String, String> {
        self.build_variables
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }
}

#[derive(Debug, Default)]
pub(in crate::server) struct ProjectTable {
    entries: FxHashMap<Uri, ProjectSettings>,
    reads: FxHashSet<Uri>,
    /// `None` for a file that can't be read.
    variable_contents: FxHashMap<Uri, Option<String>>,
    pub(in crate::server) has_discovery_response: bool,
    pub(in crate::server) has_search_request: bool,
}

impl ProjectTable {
    pub(in crate::server) fn is_manifest(uri: &Uri) -> bool {
        uri.path()
            .rsplit('/')
            .next()
            .is_some_and(|name| name == Project::FILE_NAME)
    }

    pub(in crate::server) fn select(&self, uri: &Uri) -> Option<&ProjectSettings> {
        Project::find_manifest_locations(uri)
            .iter()
            .find_map(|location| self.entries.get(location))
    }

    pub(in crate::server) fn settings<'a>(
        &'a self,
        uri: &Uri,
        fallback: &'a LanguageServerSettings,
    ) -> &'a LanguageServerSettings {
        self.select(uri)
            .map_or(fallback, |project| &project.settings)
    }

    pub(in crate::server) fn resolution(&self, uri: &Uri) -> Option<&PathResolution> {
        self.select(uri).map(|project| &project.resolution)
    }

    pub(in crate::server) fn entries(&self) -> impl Iterator<Item = &ProjectSettings> {
        self.entries.values()
    }

    pub(in crate::server) fn start_discovery(&mut self, locations: Vec<Uri>) {
        self.has_discovery_response = true;
        self.reads = locations.into_iter().collect();
    }

    pub(in crate::server) fn finish_read(&mut self, location: &Uri) -> bool {
        self.reads.remove(location)
    }

    pub(in crate::server) fn is_discovery_complete(&self) -> bool {
        self.reads.is_empty()
    }

    pub(in crate::server) fn update(&mut self, location: Uri, manifest: Manifest) -> bool {
        let project = ProjectSettings::new(&location, manifest, &self.variable_contents);

        if self.entries.get(&location) == Some(&project) {
            return false;
        }

        self.entries.insert(location, project);

        true
    }

    pub(in crate::server) fn collect_unread_variable_files(&self) -> Vec<Uri> {
        let mut files: Vec<Uri> = self
            .entries
            .values()
            .flat_map(|project| &project.variable_files)
            .filter(|uri| !self.variable_contents.contains_key(*uri))
            .cloned()
            .collect();

        files.sort_by_key(ToString::to_string);
        files.dedup();

        files
    }

    pub(in crate::server) fn is_variable_file(&self, uri: &Uri) -> bool {
        self.entries
            .values()
            .any(|project| project.variable_files.contains(uri))
    }

    pub(in crate::server) fn list_variable_file_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .entries
            .values()
            .flat_map(|project| &project.variable_files)
            .filter_map(|uri| uri.path().rsplit('/').next().map(str::to_owned))
            .collect();

        names.sort();
        names.dedup();

        names
    }

    pub(in crate::server) fn store_variable_file(
        &mut self,
        uri: &Uri,
        content: Option<String>,
    ) -> bool {
        self.variable_contents.insert(uri.clone(), content);

        let locations: Vec<Uri> = self
            .entries
            .iter()
            .filter(|(_, project)| project.variable_files.contains(uri))
            .map(|(location, _)| location.clone())
            .collect();
        let mut has_change = false;

        for location in locations {
            let manifest = self.entries[&location].manifest.clone();

            has_change |= self.update(location, manifest);
        }

        has_change
    }

    pub(in crate::server) fn remove(&mut self, location: &Uri) -> bool {
        self.entries.remove(location).is_some()
    }
}
