use gen_lsp_types as lsp;

use crate::server::Server;
use crate::server::state::AwaitedResponse;

/// A glob can't select folders, and a client reports a moved folder as the folder only, so creations and deletions
/// of every path are watched too.
#[derive(Debug, Default)]
pub(in crate::server) struct FileWatcher {
    pattern: Option<String>,
    variable_file_names: Vec<String>,
}

impl FileWatcher {
    const CREATE_AND_DELETE: lsp::WatchKind = lsp::WatchKind::Custom(1 | 4);
    const EVERY_PATH: &str = "**/*";
    const ID: &str = "greybel-file-watcher";
    const MANIFEST: &str = "**/greybel.json";
    const METHOD: &str = "workspace/didChangeWatchedFiles";
}

impl Server {
    pub(in crate::server) fn watch_files(&mut self) {
        if !self.client.watcher_registration {
            return;
        }

        let pattern = self.source_file_pattern();
        let variable_file_names = self.projects.list_variable_file_names();

        if self.file_watcher.pattern.as_ref() == Some(&pattern)
            && self.file_watcher.variable_file_names == variable_file_names
        {
            return;
        }

        if self.file_watcher.pattern.is_some() {
            let unregistration = lsp::Unregistration {
                id: FileWatcher::ID.to_owned(),
                method: FileWatcher::METHOD.to_owned(),
            };

            self.outbound.request::<lsp::UnregistrationRequest>(
                lsp::UnregistrationParams::new(vec![unregistration]),
                AwaitedResponse::Registration,
            );
        }

        let variable_watchers = variable_file_names.iter().map(|name| {
            lsp::FileSystemWatcher::new(
                lsp::GlobPattern::Pattern(format!("**/{name}")),
                Some(lsp::WatchKind::Change),
            )
        });
        let options = lsp::DidChangeWatchedFilesRegistrationOptions::new(
            vec![
                lsp::FileSystemWatcher::new(
                    lsp::GlobPattern::Pattern(pattern.clone()),
                    Some(lsp::WatchKind::Change),
                ),
                lsp::FileSystemWatcher::new(
                    lsp::GlobPattern::Pattern(FileWatcher::EVERY_PATH.to_owned()),
                    Some(FileWatcher::CREATE_AND_DELETE),
                ),
                lsp::FileSystemWatcher::new(
                    lsp::GlobPattern::Pattern(FileWatcher::MANIFEST.to_owned()),
                    Some(lsp::WatchKind::Change),
                ),
            ]
            .into_iter()
            .chain(variable_watchers)
            .collect(),
        );
        let registration = lsp::Registration::new(
            FileWatcher::ID.to_owned(),
            FileWatcher::METHOD.to_owned(),
            serde_json::to_value(options).ok(),
        );

        self.outbound.request::<lsp::RegistrationRequest>(
            lsp::RegistrationParams::new(vec![registration]),
            AwaitedResponse::Registration,
        );
        self.file_watcher.pattern = Some(pattern);
        self.file_watcher.variable_file_names = variable_file_names;
    }
}
