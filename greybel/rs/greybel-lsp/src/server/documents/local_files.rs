use greybel_documents::{DocumentOptions, ResourceProvider, SourceFile, Uri};
use greybel_library::Library;
use greybel_type_analyzer::UnresolvedFileIndex;
use rustc_hash::FxHashSet;

use crate::server::Server;
use crate::server::parallel::map_parallel;
use crate::server::state::{FileAccess, ProjectTable};

impl Server {
    /// Total length of the source files that stay in memory with their syntax trees between requests.
    const RESIDENT_TEXT_LIMIT: usize = 32 * 1024 * 1024;

    /// Keeps `files` in memory for the next request if they can be checked for changes then, and returns the rest.
    pub(in crate::server) fn keep_released_files(
        &mut self,
        files: Vec<SourceFile>,
    ) -> Vec<SourceFile> {
        let db = self.workspace.db();
        let text_length: usize = self
            .workspace
            .files()
            .filter_map(|file| file.text(db).as_ref().map(|text| text.len()))
            .sum();

        if !matches!(self.access, FileAccess::Local(_)) || text_length > Self::RESIDENT_TEXT_LIMIT {
            self.released_files.clear();

            return files;
        }

        self.released_files = files.into_iter().map(|file| file.uri(db).clone()).collect();

        Vec::new()
    }

    /// Brings the files that an analysis of `roots` reads into memory, and up to date if they were kept there after
    /// their release: nobody has to tell the server of their changes.
    pub(in crate::server) fn read_program_files(&mut self, roots: &[Uri]) {
        let FileAccess::Local(provider) = &self.access else {
            return;
        };
        let provider = provider.clone();
        let mut known_uris: FxHashSet<Uri> = FxHashSet::default();

        loop {
            let uris: Vec<Uri> = self
                .analyzer()
                .import_closure(roots)
                .into_iter()
                .filter(|uri| {
                    !self.documents.is_open(uri)
                        && !self.fetch_handle.has_active_read(uri)
                        && (self.released_files.contains(uri)
                            || self.sidx.contains(uri) && self.workspace.text(uri).is_none())
                })
                .filter(|uri| known_uris.insert(uri.clone()))
                .collect();

            if uris.is_empty() {
                break;
            }

            let contents = map_parallel(&uris, |uri| provider.read(uri).ok().flatten());
            let mut changed_uris = Vec::new();

            for (uri, content) in uris.into_iter().zip(contents) {
                let is_resident = self.released_files.remove(&uri);

                match content {
                    Some(text) if self.workspace.text(&uri).as_deref() != Some(text.as_str()) => {
                        let options = self.create_document_options_for(&uri);

                        self.workspace.set_file_options(&uri, options);
                        self.workspace.set_file(&uri, text);
                        self.sidx.remove(&uri);
                        changed_uris.push(uri);
                    }
                    None if is_resident => {
                        self.workspace.remove_file(&uri);
                    }
                    _ => {}
                }
            }

            self.analyzer().parse_files(&changed_uris);
        }
    }

    /// Indexes `uris` and returns those that have to be read one by one.
    pub(in crate::server) fn index_files(&mut self, uris: Vec<Uri>) -> Vec<Uri> {
        let FileAccess::Local(provider) = &self.access else {
            return uris;
        };
        let provider = provider.clone();
        let (files, others): (Vec<Uri>, Vec<Uri>) =
            uris.into_iter().partition(|uri| self.is_indexed_only(uri));
        let files: Vec<(Uri, DocumentOptions)> = files
            .into_iter()
            .map(|uri| {
                let options = self.create_document_options_for(&uri);

                (uri, options)
            })
            .collect();
        let indexes = map_parallel(&files, |(uri, options)| {
            let text = provider.read(uri).ok().flatten()?;

            Some(UnresolvedFileIndex::new(uri, &text, options))
        });

        for ((uri, _), index) in files.into_iter().zip(indexes) {
            match index {
                Some(index) => {
                    let index = index.resolve(|target| self.resolve_relative(&uri, target));

                    self.sidx.insert(uri, index);
                }
                None => {
                    self.workspace.remove_file(&uri);
                    self.sidx.remove(&uri);
                }
            }
        }

        others
    }

    /// Whether a read of `uri` does nothing but index it.
    fn is_indexed_only(&self, uri: &Uri) -> bool {
        !Library::is_module(uri)
            && !self.projects.is_variable_file(uri)
            && !ProjectTable::is_manifest(uri)
            && !self.documents.is_open(uri)
            && self.workspace.text(uri).is_none()
            && !self.fetch_handle.has_active_read(uri)
    }
}
