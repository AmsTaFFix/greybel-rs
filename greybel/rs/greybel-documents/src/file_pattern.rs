use globset::{GlobBuilder, GlobMatcher};
use vscode_uri::Uri;

#[derive(Debug, Clone)]
pub struct FilePattern {
    include: GlobMatcher,
    exclude: Option<GlobMatcher>,
}

impl FilePattern {
    #[must_use]
    pub fn new(include: &str, exclude: Option<&str>) -> Option<Self> {
        Some(Self {
            include: Self::compile_matcher(include)?,
            exclude: exclude.and_then(Self::compile_matcher),
        })
    }

    #[must_use]
    pub fn includes_file(&self, relative: &str) -> bool {
        self.include.is_match(relative) && !self.is_excluded(relative)
    }

    #[must_use]
    pub fn excludes_folder(&self, relative: &str) -> bool {
        self.is_excluded(relative) || self.is_excluded(&format!("{relative}/"))
    }

    #[must_use]
    pub fn includes_uri(&self, folders: &[Uri], uri: &Uri) -> bool {
        Self::find_relative_path(folders, uri).is_some_and(|relative| {
            !self.is_in_excluded_folder(relative) && self.includes_file(relative)
        })
    }

    #[must_use]
    pub fn searchable_folder<'a>(&self, folders: &[Uri], uri: &'a Uri) -> Option<&'a str> {
        Self::find_relative_path(folders, uri).filter(|relative| {
            !self.is_in_excluded_folder(relative) && !self.excludes_folder(relative)
        })
    }

    #[must_use]
    pub fn find_relative_path<'a>(folders: &[Uri], uri: &'a Uri) -> Option<&'a str> {
        folders
            .iter()
            .find_map(|folder| Self::strip_folder(folder, uri))
    }

    fn is_in_excluded_folder(&self, relative: &str) -> bool {
        relative
            .match_indices('/')
            .any(|(index, _)| self.excludes_folder(&relative[..index]))
    }

    fn strip_folder<'a>(folder: &Uri, uri: &'a Uri) -> Option<&'a str> {
        crate::PathResolution::strip_folder(folder, uri).filter(|relative| !relative.is_empty())
    }

    fn is_excluded(&self, relative: &str) -> bool {
        self.exclude
            .as_ref()
            .is_some_and(|exclude| exclude.is_match(relative))
    }

    fn compile_matcher(pattern: &str) -> Option<GlobMatcher> {
        GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .ok()
            .map(|glob| glob.compile_matcher())
    }
}
