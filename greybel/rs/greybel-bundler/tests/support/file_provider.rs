use std::collections::BTreeMap;
use std::io;

use greybel_documents::{PathResolution, ResourceProvider, Uri};

pub struct FileMemoryProvider {
    files: BTreeMap<String, String>,
}

impl FileMemoryProvider {
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, code)| (Uri::file(path).path().to_owned(), (*code).to_owned()))
                .collect(),
        }
    }
}

impl ResourceProvider for FileMemoryProvider {
    fn resolve(&self, target: &str) -> Uri {
        Uri::file(target)
    }

    fn resolve_relative(&self, source: &Uri, target: &str) -> Uri {
        PathResolution::default().join(source, target)
    }

    fn read(&self, uri: &Uri) -> io::Result<Option<String>> {
        Ok(self.files.get(uri.path()).cloned())
    }
}
