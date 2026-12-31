use std::collections::BTreeMap;
use std::io;

use greybel_documents::{
    AsyncResourceProvider, FilePattern, PathResolution, ResourceProvider, Uri,
};
use vscode_uri::PosixPath;

#[derive(Debug, Clone, Default)]
pub struct MemoryProvider {
    files: BTreeMap<String, String>,
    binary_files: BTreeMap<String, Vec<u8>>,
    resolution: PathResolution,
}

impl MemoryProvider {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_resolution(resolution: PathResolution) -> Self {
        Self {
            files: BTreeMap::new(),
            binary_files: BTreeMap::new(),
            resolution,
        }
    }

    #[must_use]
    pub fn resolution(&self) -> &PathResolution {
        &self.resolution
    }

    #[must_use]
    pub fn create_uri(path: &str) -> Uri {
        Uri::memory(&Self::normalize(path))
    }

    pub fn insert(&mut self, path: &str, content: impl Into<String>) -> Option<String> {
        self.files.insert(Self::normalize(path), content.into())
    }

    pub fn insert_bytes(&mut self, path: &str, content: Vec<u8>) -> Option<Vec<u8>> {
        self.binary_files.insert(Self::normalize(path), content)
    }

    pub fn remove(&mut self, path: &str) -> Option<String> {
        self.files.remove(&Self::normalize(path))
    }

    #[must_use]
    pub fn contains(&self, path: &str) -> bool {
        self.files.contains_key(&Self::normalize(path))
    }

    #[must_use]
    pub fn content(&self, path: &str) -> Option<&str> {
        self.files.get(&Self::normalize(path)).map(String::as_str)
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn uris(&self) -> impl Iterator<Item = Uri> + '_ {
        self.paths()
            .chain(self.binary_files.keys().map(String::as_str))
            .map(Uri::memory)
    }

    fn uri_content(&self, uri: &Uri) -> Option<&str> {
        if uri.scheme() != Uri::MEMORY || !uri.authority().is_empty() {
            return None;
        }

        self.files.get(uri.path()).map(String::as_str)
    }

    fn normalize(path: &str) -> String {
        PosixPath::resolve(&["/", path])
    }
}

impl<P: AsRef<str>, C: Into<String>> FromIterator<(P, C)> for MemoryProvider {
    fn from_iter<I: IntoIterator<Item = (P, C)>>(files: I) -> Self {
        let mut provider = Self::new();

        for (path, content) in files {
            provider.insert(path.as_ref(), content);
        }

        provider
    }
}

impl ResourceProvider for MemoryProvider {
    fn resolve(&self, target: &str) -> Uri {
        if Uri::has_scheme(target)
            && let Ok(uri) = Uri::parse(target)
        {
            return uri;
        }

        Self::create_uri(target)
    }

    fn resolve_relative(&self, source: &Uri, target: &str) -> Uri {
        self.resolution
            .resolve_relative(source, target, |uri| self.uri_content(uri).is_some())
    }

    fn read(&self, uri: &Uri) -> io::Result<Option<String>> {
        Ok(self.uri_content(uri).map(str::to_owned))
    }
}

impl AsyncResourceProvider for MemoryProvider {
    async fn resolve(&self, target: &str) -> io::Result<Uri> {
        Ok(ResourceProvider::resolve(self, target))
    }

    async fn resolve_relative(&self, source: &Uri, target: &str) -> io::Result<Uri> {
        Ok(ResourceProvider::resolve_relative(self, source, target))
    }

    async fn read(&self, uri: &Uri) -> io::Result<Option<String>> {
        ResourceProvider::read(self, uri)
    }

    async fn find_files(
        &self,
        folder: &Uri,
        include: &str,
        exclude: Option<&str>,
    ) -> io::Result<Vec<Uri>> {
        let Some(pattern) = FilePattern::new(include, exclude) else {
            return Ok(Vec::new());
        };

        Ok(self
            .uris()
            .filter(|uri| pattern.includes_uri(std::slice::from_ref(folder), uri))
            .collect())
    }

    async fn read_bytes(&self, uri: &Uri) -> io::Result<Option<Vec<u8>>> {
        if uri.scheme() != Uri::MEMORY || !uri.authority().is_empty() {
            return Ok(None);
        }

        Ok(self.binary_files.get(uri.path()).cloned().or_else(|| {
            self.files
                .get(uri.path())
                .map(|content| content.as_bytes().to_vec())
        }))
    }
}
