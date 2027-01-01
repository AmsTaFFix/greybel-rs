use gen_lsp_types as lsp;
use greybel_documents::{DocumentOptions, PathResolution, Uri};
use greybel_project::{Manifest, SourceSettings};

use crate::client_requests::{FileSearch, FindFilesRequest};
use crate::server::Server;
use crate::server::state::{AwaitedResponse, FileAccess, ProjectTable};
use crate::settings::LanguageServerSettings;

impl Server {
    pub(in crate::server) fn settings_for(&self, uri: &Uri) -> &LanguageServerSettings {
        self.projects.settings(uri, &self.settings)
    }

    pub(in crate::server) fn find_projects(&mut self) {
        self.projects.has_search_request = true;

        let params = FindFilesRequest {
            include: format!("**/{}", greybel_project::Project::FILE_NAME),
            exclude: Some(SourceSettings::default().exclude),
        };

        match &self.access {
            FileAccess::Client(_) => self
                .outbound
                .request::<FileSearch>(params, AwaitedResponse::ProjectSearch),
            #[cfg(not(target_family = "wasm"))]
            FileAccess::Local(provider) => {
                let uris = provider.find(&params.include, params.exclude.as_deref());

                self.handle_project_files(uris);
            }
        }
    }

    pub(in crate::server) fn handle_project_files(&mut self, mut locations: Vec<Uri>) {
        // Discovery waits for the manifest in every location, which another file never provides.
        locations.retain(ProjectTable::is_manifest);

        let is_empty = locations.is_empty();

        self.projects.start_discovery(locations.clone());
        for location in locations {
            self.read_file(&location);
        }

        if is_empty {
            self.refresh_document_options();
            self.find_files();
        }
    }

    pub(in crate::server) fn handle_manifest_read(
        &mut self,
        location: &Uri,
        content: Option<String>,
    ) {
        let is_discovery_read = self.projects.finish_read(location);
        let has_project_change = match content {
            Some(text) => match Manifest::parse(&text) {
                Ok(manifest) => self.projects.update(location.clone(), manifest),
                Err(error) => {
                    self.outbound
                        .notify::<lsp::ShowMessageNotification>(lsp::ShowMessageParams {
                            kind: lsp::MessageType::Warning,
                            message: format!(
                                "greybel-lsp ignores the `{location}` manifest: {error}"
                            ),
                        });

                    false
                }
            },
            None => self.projects.remove(location),
        };

        for file in self.projects.collect_unread_variable_files() {
            self.read_file(&file);
        }

        if is_discovery_read && !self.projects.is_discovery_complete() {
            return;
        }

        if !is_discovery_read && !has_project_change {
            return;
        }

        self.refresh_project_documents();
        self.find_files();
    }

    pub(in crate::server) fn handle_variable_file_read(
        &mut self,
        uri: &Uri,
        content: Option<String>,
    ) {
        if self.projects.store_variable_file(uri, content) {
            self.refresh_project_documents();
        }
    }

    pub(in crate::server) fn create_document_options_for(&self, uri: &Uri) -> DocumentOptions {
        let mut options = self.settings_for(uri).create_document_options(self.dialect);

        if let Some(project) = self.projects.select(uri) {
            options.parser.environment = project.create_environment();
        }

        options.resolution = self
            .projects
            .resolution(uri)
            .cloned()
            .unwrap_or_else(|| self.access.resolution().clone());

        options
    }

    pub(in crate::server) fn remove_project(&mut self, location: &Uri) {
        if self.projects.remove(location) {
            self.refresh_project_documents();
            self.find_files();
        }
    }

    pub(in crate::server) fn refresh_document_options(&mut self) {
        self.workspace
            .set_options(self.settings.create_document_options(self.dialect));

        let uris: Vec<Uri> = self
            .workspace
            .files()
            .map(|file| file.uri(self.workspace.db()).clone())
            .collect();

        for uri in uris {
            let options = self.create_document_options_for(&uri);

            self.workspace.set_file_options(&uri, options);
        }

        self.sidx.invalidate();

        for uri in self.sidx.uris() {
            self.read_file(&uri);
        }
    }

    pub(in crate::server) fn refresh_project_documents(&mut self) {
        self.workspace.clear_links();
        self.refresh_document_options();
        self.reload_open_documents();
    }

    pub(in crate::server) fn source_file_pattern(&self) -> String {
        if self.projects.entries().next().is_none() {
            return self.settings.file_pattern();
        }

        let mut extensions = self.settings.source.extensions.clone();

        for project in self.projects.entries() {
            extensions.extend(project.settings.source.extensions.iter().cloned());
        }

        extensions.sort();
        extensions.dedup();

        LanguageServerSettings::file_pattern_for(&extensions)
    }

    /// Uses the default when workspace projects or folders require different exclusion globs.
    pub(in crate::server) fn source_exclusion(&self) -> String {
        if self.projects.entries().next().is_none() {
            return self.settings.source.exclude.clone();
        }

        let folders_match = |folder: &Uri, project_folder: &Uri| {
            PathResolution::strip_folder(folder, project_folder) == Some("")
        };
        let mut exclusions: Vec<&String> = Vec::new();

        for project in self.projects.entries() {
            if !self
                .folders
                .iter()
                .any(|folder| folders_match(folder, &project.folder))
            {
                return SourceSettings::default().exclude;
            }

            exclusions.push(&project.settings.source.exclude);
        }

        let has_folder_without_project = self.folders.iter().any(|folder| {
            !self
                .projects
                .entries()
                .any(|project| folders_match(folder, &project.folder))
        });

        if has_folder_without_project {
            exclusions.push(&self.settings.source.exclude);
        }

        exclusions.sort();
        exclusions.dedup();

        match exclusions.as_slice() {
            [exclusion] => (*exclusion).clone(),
            _ => SourceSettings::default().exclude,
        }
    }
}
