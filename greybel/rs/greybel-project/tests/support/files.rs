use std::collections::BTreeMap;

use greybel_documents::Uri;
use greybel_project::{OpenOptions, Project, ProjectError};

pub struct FileTable<'a>(pub &'a BTreeMap<&'static str, &'static str>);

impl FileTable<'_> {
    pub fn reader(&self) -> impl FnMut(&Uri) -> Option<String> + '_ {
        |uri| {
            self.0
                .get(uri.slash_fs_path().as_str())
                .map(|text| (*text).to_owned())
        }
    }

    pub fn open(&self, document: &str) -> Result<Project, ProjectError> {
        let document = Uri::file(document);
        let folder = document.dirname().expect("a folder");

        Project::open(
            &document,
            OpenOptions {
                folder: &folder,
                profile: None,
                read: self.reader(),
            },
        )
    }
}
