use greybel_documents::Uri;
use rustc_hash::FxHashSet;

use crate::client_requests::{FileRead, ReadFileRequest};
use crate::server::state::{AwaitedResponse, Outbound};

#[derive(Debug, Default)]
pub(in crate::server) struct ClientFileTable {
    uris: FxHashSet<Uri>,
    is_listed: bool,
    reads: FxHashSet<Uri>,
}

impl ClientFileTable {
    pub(in crate::server) fn contains(&self, uri: &Uri) -> bool {
        self.uris.contains(uri)
    }

    pub(in crate::server) fn uris(&self) -> Vec<Uri> {
        let mut uris: Vec<Uri> = self.uris.iter().cloned().collect();

        uris.sort();

        uris
    }

    pub(in crate::server) fn replace_uris(&mut self, uris: FxHashSet<Uri>) {
        self.uris = uris;
        self.is_listed = true;
    }

    /// Whether the files are known and the client has sent every text that the server asked for.
    pub(in crate::server) fn is_loaded(&self) -> bool {
        self.is_listed && self.reads.is_empty()
    }

    pub(in crate::server) fn insert(&mut self, uri: Uri) {
        self.uris.insert(uri);
    }

    pub(in crate::server) fn remove(&mut self, uri: &Uri) {
        self.uris.remove(uri);
    }

    pub(in crate::server) fn remove_below(&mut self, uri: &Uri) -> Vec<Uri> {
        let prefix = format!("{}/", uri.to_string().trim_end_matches('/'));
        let below: Vec<Uri> = self
            .uris
            .iter()
            .filter(|file| file.to_string().starts_with(&prefix))
            .cloned()
            .collect();

        for file in &below {
            self.uris.remove(file);
        }

        below
    }

    pub(in crate::server) fn read(&mut self, uri: &Uri, outbound: &mut Outbound) {
        if !self.reads.insert(uri.clone()) {
            return;
        }

        let params = ReadFileRequest {
            uri: uri.to_string(),
        };

        outbound.request::<FileRead>(params, AwaitedResponse::Read(uri.clone()));
    }

    pub(in crate::server) fn finish_read(&mut self, uri: &Uri) {
        self.reads.remove(uri);
    }
}
