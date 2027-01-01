use gen_lsp_types as lsp;
#[cfg(not(target_family = "wasm"))]
use greybel_documents::ResourceProvider;
use greybel_documents::{FilePattern, PathResolution, Uri};
use greybel_library::Library;
use rustc_hash::FxHashSet;

use crate::client_requests::{FileSearch, FindFilesRequest};
use crate::from_lsp::TryFromLsp;
use crate::server::Server;
use crate::server::state::{AwaitedResponse, FileAccess};

impl Server {
    pub(in crate::server) fn find_files(&mut self) {
        self.watch_files();

        if !self.projects.has_discovery_response {
            if !self.projects.has_search_request {
                self.find_projects();
            }

            return;
        }

        let exclude = self.source_exclusion();
        let params = FindFilesRequest {
            include: self.source_file_pattern(),
            exclude: (!exclude.is_empty()).then_some(exclude),
        };

        match &self.access {
            FileAccess::Client(_) => self
                .outbound
                .request::<FileSearch>(params, AwaitedResponse::FileSearch),
            #[cfg(not(target_family = "wasm"))]
            FileAccess::Local(provider) => {
                let uris = provider.find(&params.include, params.exclude.as_deref());

                self.handle_find_files(uris.into_iter().collect());
            }
        }
    }

    pub(in crate::server) fn handle_find_files(&mut self, uris: FxHashSet<Uri>) {
        let uris: FxHashSet<Uri> = uris.into_iter().filter(|uri| self.is_source(uri)).collect();
        let folders = &self.folders;

        self.sidx.retain(|uri| {
            uris.contains(uri)
                || !folders
                    .iter()
                    .any(|folder| PathResolution::contains(folder, uri))
        });
        self.files.replace_uris(uris);

        let unread_uris = self
            .files
            .uris()
            .into_iter()
            .filter(|uri| {
                !self.documents.is_open(uri)
                    && self.workspace.text(uri).is_none()
                    && !self.sidx.contains(uri)
            })
            .collect();

        self.read_files(unread_uris);

        self.reload_open_documents();
        self.run_requests_before_files();
    }

    pub(in crate::server) fn read_files(&mut self, uris: Vec<Uri>) {
        #[cfg(not(target_family = "wasm"))]
        let uris = self.index_files(uris);

        for uri in uris {
            self.read_file(&uri);
        }
    }

    pub(in crate::server) fn read_file(&mut self, uri: &Uri) {
        if let Some(source) = Library::read(uri) {
            self.handle_file_read(uri, Some(source.to_owned()));

            return;
        }

        match &self.access {
            FileAccess::Client(_) => self.files.read(uri, &mut self.outbound),
            #[cfg(not(target_family = "wasm"))]
            FileAccess::Local(provider) => {
                let content = provider.read(uri).ok().flatten();

                self.handle_file_read(uri, content);
            }
        }
    }

    pub(in crate::server) fn handle_file_read(&mut self, uri: &Uri, content: Option<String>) {
        self.files.finish_read(uri);

        if self.projects.is_variable_file(uri) {
            self.handle_variable_file_read(uri, content);
            self.execute_all();

            return;
        }

        if crate::server::state::ProjectTable::is_manifest(uri) {
            self.handle_manifest_read(uri, content);
            self.execute_all();

            return;
        }

        if !self.documents.is_open(uri) {
            match content {
                Some(text)
                    if self.workspace.text(uri).is_some()
                        || self.fetch_handle.has_active_read(uri) =>
                {
                    if self.workspace.text(uri).as_deref() != Some(text.as_str()) {
                        let options = self.create_document_options_for(uri);

                        self.workspace.set_file_options(uri, options);
                        self.workspace.set_file(uri, text);
                        self.load(uri);
                    }
                }
                Some(text) => {
                    if !self
                        .sidx
                        .get(uri)
                        .is_some_and(|file_index| file_index.matches_text(&text))
                    {
                        self.sidx_file(uri, &text);
                    }
                }
                None => {
                    self.workspace.remove_file(uri);
                    self.sidx.remove(uri);
                }
            }
        }

        self.execute_all();
    }

    /// A created file of the pattern is added and read on its own; any other created path is searched as a folder,
    /// since a client reports a folder moved into the workspace only as the folder. One batch makes at most one
    /// folder search.
    pub(in crate::server) fn did_change_watched_files(
        &mut self,
        params: lsp::DidChangeWatchedFilesParams,
    ) {
        let mut created_files = Vec::new();
        let mut created_folders = Vec::new();

        for change in params.changes {
            let Some(uri) = Uri::try_from_lsp(&change.uri) else {
                continue;
            };

            if self.projects.is_variable_file(&uri) {
                match change.kind {
                    lsp::FileChangeType::Created | lsp::FileChangeType::Changed => {
                        self.read_file(&uri);
                    }
                    lsp::FileChangeType::Deleted => self.handle_variable_file_read(&uri, None),
                    lsp::FileChangeType::Custom(_) => {}
                }

                continue;
            }

            if crate::server::state::ProjectTable::is_manifest(&uri) {
                match change.kind {
                    lsp::FileChangeType::Created | lsp::FileChangeType::Changed => {
                        self.read_file(&uri);
                    }
                    lsp::FileChangeType::Deleted => self.remove_project(&uri),
                    lsp::FileChangeType::Custom(_) => {}
                }

                continue;
            }

            match change.kind {
                lsp::FileChangeType::Created
                    if self.is_source(&uri) && !self.is_local_folder(&uri) =>
                {
                    created_files.push(uri);
                }
                lsp::FileChangeType::Created => {
                    if self.is_searchable_folder(&uri) {
                        created_folders.push(uri);
                    } else {
                        self.read_workspace_file(&uri);
                    }
                }
                lsp::FileChangeType::Changed => self.read_workspace_file(&uri),
                lsp::FileChangeType::Deleted => {
                    let uris_below = self.files.remove_below(&uri);

                    self.files.remove(&uri);

                    for file in std::iter::once(uri).chain(uris_below) {
                        if !self.documents.is_open(&file) && self.workspace.file(&file).is_some() {
                            self.workspace.remove_file(&file);
                        }

                        self.sidx.remove(&file);
                    }
                }
                lsp::FileChangeType::Custom(_) => {}
            }
        }

        for uri in &created_files {
            if self.files.contains(uri) {
                self.read_workspace_file(uri);
            }
        }

        self.add_files(created_files);

        self.search_folders(created_folders);

        self.reload_open_documents();
    }

    pub(in crate::server) fn add_files(&mut self, uris: Vec<Uri>) {
        for uri in uris {
            if self.files.contains(&uri) || !self.is_source(&uri) {
                continue;
            }

            self.files.insert(uri.clone());

            if !self.documents.is_open(&uri) {
                self.read_file(&uri);
            }
        }
    }

    fn read_workspace_file(&mut self, uri: &Uri) {
        if self.is_source(uri)
            && !self.documents.is_open(uri)
            && (self.workspace.file(uri).is_some() || self.sidx.contains(uri))
        {
            self.read_file(uri);
        }
    }

    fn source_pattern_for(&self, uri: &Uri) -> Option<FilePattern> {
        let settings = self.settings_for(uri);
        let exclude = &settings.source.exclude;

        FilePattern::new(
            &settings.file_pattern(),
            (!exclude.is_empty()).then_some(exclude.as_str()),
        )
    }

    fn is_source(&self, uri: &Uri) -> bool {
        let Some(pattern) = self.source_pattern_for(uri) else {
            return false;
        };

        if let Some(project) = self.projects.select(uri) {
            !project.contains_output(uri)
                && pattern.includes_uri(std::slice::from_ref(&project.folder), uri)
        } else {
            pattern.includes_uri(&self.folders, uri)
        }
    }

    /// Inside a workspace folder, outside excluded folders and outside the build output of its project.
    fn is_searchable_folder(&self, uri: &Uri) -> bool {
        if FilePattern::find_relative_path(&self.folders, uri).is_none() {
            return false;
        }

        let Some(pattern) = self.source_pattern_for(uri) else {
            return false;
        };

        if let Some(project) = self.projects.select(uri) {
            !project.contains_output(uri)
                && pattern
                    .searchable_folder(std::slice::from_ref(&project.folder), uri)
                    .is_some()
        } else {
            pattern.searchable_folder(&self.folders, uri).is_some()
        }
    }

    /// Whether `uri` is a folder of the server's file system, such as a folder named like a script; files the client
    /// reads are taken for what their name says.
    #[cfg_attr(
        target_family = "wasm",
        expect(
            unused_variables,
            reason = "a WebAssembly server reads files through the client only"
        )
    )]
    fn is_local_folder(&self, uri: &Uri) -> bool {
        match &self.access {
            FileAccess::Client(_) => false,
            #[cfg(not(target_family = "wasm"))]
            FileAccess::Local(_) => std::path::Path::new(&uri.fs_path()).is_dir(),
        }
    }
}
