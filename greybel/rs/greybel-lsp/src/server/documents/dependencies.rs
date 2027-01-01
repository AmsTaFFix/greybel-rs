#[cfg(not(target_family = "wasm"))]
use greybel_documents::ResourceProvider;
use greybel_documents::{DependencyResolver, Resolution, ResourceRequest, ResourceResponse, Uri};
#[cfg(not(target_family = "wasm"))]
use greybel_documents_fs_provider::FsProvider;

use crate::server::Server;
use crate::server::state::{FileAccess, PendingFetch};

impl Server {
    pub(in crate::server) fn load(&mut self, uri: &Uri) {
        self.fetch_handle.cancel(uri);
        self.fetch_handle.active_fetches.push(PendingFetch {
            entry: uri.clone(),
            resolver: DependencyResolver::new(uri.clone()),
            batch: Vec::new(),
        });
        self.execute_all();
    }

    /// Loads each of `roots` with its imports, except those that are already in memory with all of them.
    pub(in crate::server) fn load_all(&mut self, roots: &[Uri]) {
        self.workspace.db_mut().keep_syntax();

        #[cfg(not(target_family = "wasm"))]
        self.read_program_files(roots);

        let mut loaded_files = self.analyzer().find_loaded_files();

        for root in roots {
            if self.fetch_handle.has_active_fetch(root)
                || self
                    .workspace
                    .file(root)
                    .is_some_and(|file| loaded_files.contains(&file))
            {
                continue;
            }

            self.load(root);

            if !self.fetch_handle.has_active_fetch(root) {
                self.analyzer().extend_with_imports(&mut loaded_files, root);
            }
        }
    }

    pub(in crate::server) fn reload_open_documents(&mut self) {
        for uri in self.documents.uris() {
            self.load(&uri);
        }
    }

    pub(in crate::server) fn execute_all(&mut self) {
        let active_fetches = std::mem::take(&mut self.fetch_handle.active_fetches);

        for mut fetch in active_fetches {
            if !self.finish_fetch(&mut fetch) {
                self.fetch_handle.active_fetches.push(fetch);
            }
        }

        self.respond_import_searches();
    }

    fn finish_fetch(&mut self, fetch: &mut PendingFetch) -> bool {
        loop {
            if fetch.batch.is_empty() {
                match fetch.resolver.advance(&self.workspace) {
                    Resolution::Complete => return true,
                    Resolution::Requests(requests) => fetch.batch = requests,
                }
            }

            let responses: Vec<ResourceResponse> = fetch
                .batch
                .iter()
                .filter_map(|request| self.resolve_resource(request))
                .collect();

            if responses.len() < fetch.batch.len() {
                return false;
            }

            for request in &fetch.batch {
                if let ResourceRequest::Read(uri) = request {
                    let options = self.create_document_options_for(uri);

                    self.workspace.set_file_options(uri, options);
                }
            }

            fetch
                .resolver
                .process_responses(&mut self.workspace, responses);

            for request in &fetch.batch {
                if let ResourceRequest::Read(uri) = request
                    && self.workspace.text(uri).is_some()
                {
                    self.sidx.remove(uri);
                }
            }

            fetch.batch.clear();
        }
    }

    fn resolve_resource(&mut self, request: &ResourceRequest) -> Option<ResourceResponse> {
        if let Some(response) = request.respond_from_library() {
            return Some(response);
        }

        match request {
            ResourceRequest::RelativeTo { source, target } => {
                Some(ResourceResponse::Uri(self.resolve_relative(source, target)))
            }
            ResourceRequest::Read(uri) => {
                if let Some(text) = self.workspace.text(uri) {
                    return Some(ResourceResponse::Content(Some(text.to_string())));
                }

                if self.workspace.file(uri).is_some() && !self.sidx.contains(uri) {
                    return Some(ResourceResponse::Content(None));
                }

                match &self.access {
                    FileAccess::Client(_) => {
                        self.files.read(uri, &mut self.outbound);

                        None
                    }
                    #[cfg(not(target_family = "wasm"))]
                    FileAccess::Local(provider) => {
                        Some(ResourceResponse::Content(provider.read(uri).ok().flatten()))
                    }
                }
            }
        }
    }

    pub(in crate::server) fn resolve_relative(&self, source: &Uri, target: &str) -> Uri {
        let resolution = self
            .projects
            .resolution(source)
            .unwrap_or_else(|| self.access.resolution());

        resolution.resolve_relative(source, target, |uri| self.exists(uri))
    }

    fn exists(&self, uri: &Uri) -> bool {
        if self.files.contains(uri) || self.workspace.text(uri).is_some() || self.sidx.contains(uri)
        {
            return true;
        }

        match &self.access {
            FileAccess::Client(_) => false,
            #[cfg(not(target_family = "wasm"))]
            FileAccess::Local(_) => FsProvider::exists(uri),
        }
    }
}
