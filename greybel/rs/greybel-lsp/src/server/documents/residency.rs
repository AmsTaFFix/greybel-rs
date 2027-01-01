use gen_lsp_types::{self as lsp, Request as _};
use greybel_documents::Uri;
use greybel_type_analyzer::{Analyzer, Database, FileIndex, FileRenames, SharedModules};
use rustc_hash::FxHashSet;

use crate::client_requests::{MemberMove, PossibleReferences};
use crate::error::ResponseError;
use crate::message::{Message, Request, Response};
use crate::server::Server;
use crate::server::state::RecentRootCache;

impl Server {
    pub(in crate::server) fn open_program_roots(&self) -> Vec<Uri> {
        let mut roots = Vec::new();
        let mut known_roots = FxHashSet::default();

        for uri in self.documents.uris() {
            for root in std::iter::once(uri.clone()).chain(self.program_uris(&uri)) {
                if known_roots.insert(root.clone()) {
                    roots.push(root);
                }
            }
        }

        roots
    }

    pub(in crate::server) fn release_memory(&mut self) {
        if !self.fetch_handle.is_idle() {
            return;
        }

        let open_program_roots = self.open_program_roots();
        let roots: Vec<Uri> = open_program_roots
            .iter()
            .chain(self.recent_roots.uris())
            .cloned()
            .collect();

        if roots.is_empty() {
            SharedModules::clear(&mut self.workspace);
        }

        let shared_modules = SharedModules::files(self.workspace.db())
            .iter()
            .map(|module| module.uri(self.workspace.db()).clone());
        let roots: Vec<Uri> = roots.into_iter().chain(shared_modules).collect();
        let closure = self.analyzer().import_closure(&roots);
        let db = self.workspace.db();
        let obsolete_files: Vec<_> = self
            .workspace
            .files()
            .filter(|file| {
                let uri = file.uri(db);

                file.text(db).is_some() && !closure.contains(uri) && !self.documents.is_open(uri)
            })
            .collect();

        #[cfg(not(target_family = "wasm"))]
        let obsolete_files = self.keep_released_files(obsolete_files);

        for file in obsolete_files {
            let uri = file.uri(self.workspace.db()).clone();
            let file_index = FileIndex::from_file(self.workspace.db(), file, |target| {
                self.resolve_relative(&uri, target)
            });

            self.sidx.insert(uri.clone(), file_index);
            self.workspace.remove_file(&uri);
        }

        self.diagnostic_cache
            .prune(Analyzer::with_sidx(&self.workspace, &self.sidx));

        let db = self.workspace.db();
        let resident: Vec<_> = self
            .workspace
            .files()
            .filter(|file| file.text(db).is_some())
            .collect();

        self.workspace.db_mut().retain(
            &resident,
            (open_program_roots.len() + RecentRootCache::CAPACITY).min(Database::ANALYSIS_LIMIT),
        );
    }

    pub(in crate::server) fn prepare_request(&mut self, request: &Request) -> Vec<Uri> {
        if request.method == lsp::WillRenameFilesRequest::METHOD.as_str() {
            return self.prepare_file_renames(request);
        }

        let Some(uri) = Self::find_request_document(request) else {
            return Vec::new();
        };
        let roots = if Self::is_navigation(request) {
            self.analyzer().import_component(&uri)
        } else {
            let mut roots = vec![uri.clone()];

            roots.extend(self.program_uris(&uri));

            roots
        };
        let unreachable_files = if Self::is_project_reference_request(request) {
            self.find_unreachable_files(&uri, &roots)
        } else {
            Vec::new()
        };
        let open_program_roots = self.open_program_roots();

        for root in roots.iter().rev() {
            if !open_program_roots.contains(root) {
                self.recent_roots.record(root);
            }
        }

        self.load_all(&roots);
        self.load_all(&unreachable_files);

        roots
            .into_iter()
            .chain(unreachable_files)
            .filter(|root| self.fetch_handle.has_active_fetch(root))
            .collect()
    }

    fn prepare_file_renames(&mut self, request: &Request) -> Vec<Uri> {
        let renames = request
            .params::<lsp::WillRenameFilesRequest>()
            .ok()
            .and_then(|params| Self::parse_file_renames(&params).ok())
            .unwrap_or_default();
        let files = self
            .analyzer()
            .files_affected_by_renames(FileRenames(&renames));

        self.load_all(&files);

        files
            .into_iter()
            .filter(|file| self.fetch_handle.has_active_fetch(file))
            .collect()
    }

    fn find_unreachable_files(&self, uri: &Uri, component: &[Uri]) -> Vec<Uri> {
        let project = self.projects.select(uri).map(|project| &project.folder);
        let component: FxHashSet<&Uri> = component.iter().collect();

        self.files
            .uris()
            .into_iter()
            .filter(|file| {
                !component.contains(file)
                    && self.projects.select(file).map(|project| &project.folder) == project
            })
            .collect()
    }

    fn is_project_reference_request(request: &Request) -> bool {
        [
            lsp::ReferencesRequest::METHOD,
            lsp::RenameRequest::METHOD,
            PossibleReferences::METHOD,
            MemberMove::METHOD,
        ]
        .iter()
        .any(|method| method.as_str() == request.method)
    }

    pub(in crate::server) fn run_request_queue(&mut self) {
        let requests = std::mem::take(&mut self.fetch_handle.request_queue);

        for (request, roots) in requests {
            if roots
                .iter()
                .any(|root| self.fetch_handle.has_active_fetch(root))
            {
                self.fetch_handle.request_queue.push((request, roots));

                continue;
            }

            let id = request.id.clone();

            self.current_request = Some(id.clone());

            let response = if self.input.has_cancellation(&id) {
                Some(Response::from_error(
                    Some(id),
                    ResponseError::create_cancellation(),
                ))
            } else {
                self.dispatch_request(request)
            };

            self.current_request = None;

            if let Some(response) = response {
                self.outbound.push(Message::Response(response));
            }
        }
    }

    fn find_request_document(request: &Request) -> Option<Uri> {
        let uri = request
            .params
            .pointer("/textDocument/uri")
            .or_else(|| request.params.pointer("/item/uri"))?
            .as_str()?;

        Uri::parse(uri).ok()
    }

    fn is_navigation(request: &Request) -> bool {
        [
            lsp::DefinitionRequest::METHOD,
            lsp::TypeDefinitionRequest::METHOD,
            lsp::ReferencesRequest::METHOD,
            lsp::DocumentHighlightRequest::METHOD,
            lsp::PrepareRenameRequest::METHOD,
            lsp::RenameRequest::METHOD,
            PossibleReferences::METHOD,
            // `incoming_calls` reads the programs naming the item, like `references`: its callers can live in a
            // file nobody opened.
            lsp::CallHierarchyIncomingCallsRequest::METHOD,
            MemberMove::METHOD,
        ]
        .iter()
        .any(|method| method.as_str() == request.method)
    }
}
