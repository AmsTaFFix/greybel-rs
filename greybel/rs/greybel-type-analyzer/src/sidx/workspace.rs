use greybel_documents::Uri;
use rustc_hash::FxHashMap;

use super::FileIndex;

#[derive(Debug, Default)]
pub struct WorkspaceIndex {
    files: FxHashMap<Uri, FileIndex>,
}

impl WorkspaceIndex {
    #[must_use]
    pub fn get(&self, uri: &Uri) -> Option<&FileIndex> {
        self.files.get(uri)
    }

    #[must_use]
    pub fn contains(&self, uri: &Uri) -> bool {
        self.files.contains_key(uri)
    }

    pub fn insert(&mut self, uri: Uri, file_index: FileIndex) {
        self.files.insert(uri, file_index);
    }

    pub fn remove(&mut self, uri: &Uri) -> Option<FileIndex> {
        self.files.remove(uri)
    }

    pub fn retain(&mut self, mut predicate: impl FnMut(&Uri) -> bool) {
        self.files.retain(|uri, _| predicate(uri));
    }

    /// Forces every file index to be rebuilt on its next read.
    pub fn invalidate(&mut self) {
        for file_index in self.files.values_mut() {
            file_index.invalidate();
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Uri, &FileIndex)> {
        self.files.iter()
    }

    #[must_use]
    pub fn uris(&self) -> Vec<Uri> {
        let mut uris: Vec<Uri> = self.files.keys().cloned().collect();

        uris.sort();

        uris
    }
}
