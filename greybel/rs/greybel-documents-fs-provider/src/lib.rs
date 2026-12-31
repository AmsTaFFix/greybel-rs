mod server;

use std::collections::BTreeMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use greybel_documents::{
    AsyncResourceProvider, FilePattern, PathResolution, ResourceProvider, Uri,
};
use path_slash::PathExt as _;
pub use server::DocumentServer;

#[derive(Debug, Clone, Default)]
pub struct FsProvider {
    resolution: PathResolution,
    memory: Arc<BTreeMap<Uri, String>>,
}

impl FsProvider {
    #[must_use]
    pub fn new(resolution: PathResolution) -> Self {
        Self {
            resolution,
            memory: Arc::default(),
        }
    }

    #[must_use]
    pub fn with_memory(mut self, files: Arc<BTreeMap<Uri, String>>) -> Self {
        self.memory = files;

        self
    }

    #[must_use]
    pub fn resolution(&self) -> &PathResolution {
        &self.resolution
    }

    #[must_use]
    pub fn create_uri(path: &Path) -> Uri {
        Uri::file(&Self::make_absolute(path).to_string_lossy())
    }

    #[must_use]
    pub fn read_current_folder() -> Uri {
        Self::create_uri(Path::new("."))
    }

    #[must_use]
    pub fn path(uri: &Uri) -> Option<PathBuf> {
        (uri.scheme() == Uri::FILE).then(|| PathBuf::from(uri.fs_path()))
    }

    #[must_use]
    pub fn exists(uri: &Uri) -> bool {
        Self::path(uri).is_some_and(|path| path.exists())
    }

    #[must_use]
    pub fn text(uri: &Uri) -> Option<String> {
        Self::path(uri).and_then(|path| std::fs::read_to_string(path).ok())
    }

    #[must_use]
    pub fn display_path(uri: &Uri) -> String {
        let Some(path) = Self::path(uri) else {
            return uri.to_string();
        };
        let relative = std::env::current_dir()
            .ok()
            .and_then(|folder| path.strip_prefix(folder).ok().map(Path::to_path_buf));

        relative.unwrap_or(path).display().to_string()
    }

    #[must_use]
    pub fn files(path: &Path) -> Vec<Uri> {
        if path.is_dir() {
            Self::find_in(path, "**/*")
        } else if path.is_file() {
            vec![Self::create_uri(path)]
        } else {
            Vec::new()
        }
    }

    /// Files within `folder` whose path relative to it matches `include` and not `exclude`.
    #[must_use]
    pub fn find_within_folder(folder: &Path, include: &str, exclude: Option<&str>) -> Vec<Uri> {
        let Some(pattern) = FilePattern::new(include, exclude) else {
            return Vec::new();
        };
        let folder = Self::make_absolute(folder);
        let mut files = Vec::new();

        Self::walk(&folder, &folder, &pattern, &mut files);
        files.sort();

        files
    }

    #[must_use]
    pub fn find_in(folder: &Path, include: &str) -> Vec<Uri> {
        let resolution =
            PathResolution::new(Vec::<String>::new()).with_folders([Self::create_uri(folder)]);

        Self::new(resolution).find(include, None)
    }

    #[must_use]
    pub fn find(&self, include: &str, exclude: Option<&str>) -> Vec<Uri> {
        let Some(pattern) = FilePattern::new(include, exclude) else {
            return Vec::new();
        };
        let mut files = Vec::new();

        for folder in self.resolution.folders().iter().filter_map(Self::path) {
            Self::walk(&folder, &folder, &pattern, &mut files);
        }

        files.sort();
        files.dedup();

        files
    }

    #[must_use]
    pub fn find_below(&self, directory: &Uri, include: &str, exclude: Option<&str>) -> Vec<Uri> {
        let (Some(pattern), Some(directory)) =
            (FilePattern::new(include, exclude), Self::path(directory))
        else {
            return Vec::new();
        };
        let Some(folder) = self
            .resolution
            .folders()
            .iter()
            .filter_map(Self::path)
            .find(|folder| directory.starts_with(folder))
        else {
            return Vec::new();
        };
        let mut files = Vec::new();

        Self::walk(&folder, &directory, &pattern, &mut files);
        files.sort();

        files
    }

    /// Only symbolic links cost another `stat`.
    fn walk(folder: &Path, directory: &Path, pattern: &FilePattern, files: &mut Vec<Uri>) {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return;
        };

        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            let Ok(relative) = path.strip_prefix(folder) else {
                continue;
            };
            let relative = relative.to_slash_lossy();

            if kind.is_dir() {
                if !pattern.excludes_folder(&relative) {
                    Self::walk(folder, &path, pattern, files);
                }
            } else if (!kind.is_symlink() || !path.is_dir()) && pattern.includes_file(&relative) {
                files.push(Self::create_uri(&path));
            }
        }
    }

    fn make_absolute(path: &Path) -> PathBuf {
        let full_path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(path)
        };
        let mut clean_path = PathBuf::new();

        for component in full_path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    clean_path.pop();
                }
                other => clean_path.push(other),
            }
        }

        clean_path
    }
}

impl ResourceProvider for FsProvider {
    fn resolve(&self, target: &str) -> Uri {
        if Uri::has_scheme(target)
            && let Ok(uri) = Uri::parse(target)
        {
            return uri;
        }

        Self::create_uri(Path::new(target))
    }

    fn resolve_relative(&self, source: &Uri, target: &str) -> Uri {
        self.resolution.resolve_relative(source, target, |uri| {
            self.memory.contains_key(uri) || Self::exists(uri)
        })
    }

    fn read(&self, uri: &Uri) -> io::Result<Option<String>> {
        if let Some(content) = self.memory.get(uri) {
            return Ok(Some(content.clone()));
        }

        let Some(path) = Self::path(uri) else {
            return Ok(None);
        };

        match std::fs::read_to_string(path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl FsProvider {
    pub fn read_binary_file(&self, uri: &Uri) -> io::Result<Option<Vec<u8>>> {
        if let Some(content) = self.memory.get(uri) {
            return Ok(Some(content.as_bytes().to_vec()));
        }

        let Some(path) = Self::path(uri) else {
            return Ok(None);
        };

        match std::fs::read(path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl AsyncResourceProvider for FsProvider {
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
        Ok(Self::path(folder).map_or_else(Vec::new, |folder| {
            Self::find_within_folder(&folder, include, exclude)
        }))
    }

    async fn read_bytes(&self, uri: &Uri) -> io::Result<Option<Vec<u8>>> {
        self.read_binary_file(uri)
    }
}
