use greybel_documents::{FilePattern, Uri};

use crate::client_requests::{FileSearch, FindFilesRequest, FindFolderFilesRequest, FolderSearch};
use crate::server::Server;
use crate::server::state::{AwaitedResponse, FileAccess};

/// Created paths are batched while a client search is active to avoid concurrent searches.
#[derive(Debug, Default)]
pub(in crate::server) struct FolderSearchQueue {
    folders: Vec<Uri>,
    is_active: bool,
    /// The client rejected `custom/find-folder-files`, so folders are searched with `custom/find-files`.
    has_file_search_only: bool,
}

impl FolderSearchQueue {
    /// Descendant folders are already covered by their parent's recursive search.
    fn select_top_folders(folders: Vec<Uri>) -> Vec<Uri> {
        let mut entries: Vec<(String, Uri)> = folders
            .into_iter()
            .map(|folder| {
                (
                    format!("{}/", folder.to_string().trim_end_matches('/')),
                    folder,
                )
            })
            .collect();

        entries.sort_by(|(left, _), (right, _)| left.cmp(right));

        let mut top_folders: Vec<(String, Uri)> = Vec::new();

        for (key, folder) in entries {
            if top_folders
                .last()
                .is_some_and(|(top_key, _)| key.starts_with(top_key.as_str()))
            {
                continue;
            }

            top_folders.push((key, folder));
        }

        top_folders.into_iter().map(|(_, folder)| folder).collect()
    }

    fn take(&mut self) -> Option<Vec<Uri>> {
        if self.is_active || self.folders.is_empty() {
            return None;
        }

        self.is_active = true;

        Some(Self::select_top_folders(std::mem::take(&mut self.folders)))
    }
}

impl Server {
    pub(in crate::server) fn search_folders(&mut self, folders: Vec<Uri>) {
        if folders.is_empty() {
            return;
        }

        match &self.access {
            FileAccess::Client(_) => {
                self.folder_search.folders.extend(folders);
                self.start_folder_search();
            }
            #[cfg(not(target_family = "wasm"))]
            FileAccess::Local(provider) => {
                let exclude = self.source_exclusion();
                let exclude = (!exclude.is_empty()).then_some(exclude);
                let include = self.source_file_pattern();
                let uris = FolderSearchQueue::select_top_folders(folders)
                    .iter()
                    .flat_map(|folder| provider.find_below(folder, &include, exclude.as_deref()))
                    .collect();

                self.add_files(uris);
            }
        }
    }

    /// `uris` is `None` when the client rejects `custom/find-folder-files`.
    pub(in crate::server) fn handle_folder_search(
        &mut self,
        folders: Vec<Uri>,
        uris: Option<Vec<String>>,
    ) {
        self.folder_search.is_active = false;

        match uris {
            Some(uris) => {
                self.add_files(uris.iter().filter_map(|uri| Uri::parse(uri).ok()).collect());
            }
            None if !folders.is_empty() => {
                self.folder_search.has_file_search_only = true;
                self.folder_search.folders.extend(folders);
            }
            None => {}
        }

        self.start_folder_search();
    }

    fn start_folder_search(&mut self) {
        let Some(folders) = self.folder_search.take() else {
            return;
        };
        let exclude = self.source_exclusion();
        let exclude = (!exclude.is_empty()).then_some(exclude);
        let include = self.source_file_pattern();

        if !self.folder_search.has_file_search_only {
            let params = FindFolderFilesRequest {
                uris: folders.iter().map(ToString::to_string).collect(),
                include,
                exclude,
            };

            self.outbound
                .request::<FolderSearch>(params, AwaitedResponse::FolderSearch(folders));

            return;
        }

        let paths: Vec<String> = folders
            .iter()
            .filter_map(|folder| FilePattern::find_relative_path(&self.folders, folder))
            .map(GlobText::escape)
            .collect();
        let folder_glob = match paths.as_slice() {
            [] => {
                self.folder_search.is_active = false;

                return;
            }
            [path] => path.clone(),
            _ => format!("{{{}}}", paths.join(",")),
        };
        let params = FindFilesRequest {
            include: format!("{folder_glob}/{include}"),
            exclude,
        };

        self.outbound
            .request::<FileSearch>(params, AwaitedResponse::FolderSearch(Vec::new()));
    }
}

struct GlobText;

impl GlobText {
    fn escape(path: &str) -> String {
        path.chars()
            .map(|char| match char {
                '*' | '?' | '[' | ']' | '{' | '}' | ',' => format!("[{char}]"),
                _ => char.to_string(),
            })
            .collect()
    }
}
