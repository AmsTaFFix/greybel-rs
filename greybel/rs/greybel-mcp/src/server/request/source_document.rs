use std::collections::BTreeMap;
use std::path::Path;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;

use super::RequestError;

pub(crate) enum SourceDocument {
    Code(String),
    ProjectCode { code: String, folder: Uri },
    File(Uri),
}

impl SourceDocument {
    const CODE_FILE: &str = "code.src";
    pub const PREVIEW_LENGTH: usize = 40;

    pub fn from_path(path: &str) -> Result<Self, RequestError> {
        Self::resolve_file_uri(path).map(Self::File).map_err(|_| {
            if Self::is_code(path) {
                RequestError::MissingSourceFile {
                    start: Self::create_preview(path),
                }
            } else {
                RequestError::MissingFile {
                    path: std::path::absolute(path).unwrap_or_else(|_| Path::new(path).to_owned()),
                }
            }
        })
    }

    fn is_code(value: &str) -> bool {
        value.contains(['\n', '(', '"', '='])
    }

    pub fn resolve_file_uri(path: &str) -> Result<Uri, RequestError> {
        let path = Path::new(path);

        if path.is_file() {
            Ok(FsProvider::create_uri(path))
        } else {
            Err(RequestError::MissingFile {
                path: path.to_owned(),
            })
        }
    }

    fn create_preview(path: &str) -> String {
        let first_line = path.lines().next().unwrap_or_default();
        let mut start: String = first_line.chars().take(Self::PREVIEW_LENGTH).collect();

        if start.len() < path.len() {
            start.push_str("...");
        }

        start
    }

    pub fn has_project(&self) -> bool {
        matches!(self, Self::ProjectCode { .. })
    }

    pub fn into_documents(self) -> (Uri, BTreeMap<Uri, String>) {
        match self {
            Self::Code(code) => {
                let entry = FsProvider::create_uri(Path::new(Self::CODE_FILE));

                (entry.clone(), BTreeMap::from([(entry, code)]))
            }
            Self::ProjectCode { code, folder } => {
                let entry = folder
                    .join_path(&[Self::CODE_FILE])
                    .expect("a project folder and code.src form a URI");

                (entry.clone(), BTreeMap::from([(entry, code)]))
            }
            Self::File(entry) => (entry, BTreeMap::new()),
        }
    }
}
