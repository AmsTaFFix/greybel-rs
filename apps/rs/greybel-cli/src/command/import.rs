use std::path::PathBuf;
use std::rc::Rc;

use clap::Args;
use greybel_builder::SourceMapIndex;
use greybel_builder::protocol::Import;
use greybel_documents_fs_provider::FsProvider;

use super::CommandRuntime;
use super::options::{DaemonOptions, MessageHook, ProjectOptions};
use crate::report::{DeployLog, Failure, Report};

#[derive(Debug, Args)]
pub struct ImportCommand {
    #[command(flatten)]
    project: ProjectOptions,
    /// File, or the folder of files, to import.
    target_path: PathBuf,
    /// Folder in the game the files go to [default: greybel.json's build folder in the game, /root/].
    #[arg(long = "ingame-directory")]
    ingame_directory: Option<String>,
    #[command(flatten)]
    message_hook: MessageHook,
    #[command(flatten)]
    daemon: DaemonOptions,
    #[command(flatten)]
    report: Report,
}

impl ImportCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let files = FsProvider::files(&self.target_path);

        if files.is_empty() {
            return Err(Failure::from_input(format!(
                "No files in {}.",
                self.target_path.display()
            )));
        }

        let target = std::path::absolute(&self.target_path).map_err(Failure::from_input)?;
        let ingame_directory = match &self.ingame_directory {
            Some(directory) => directory.clone(),
            None => {
                self.project
                    .open_project(&files[0])?
                    .manifest
                    .build
                    .ingame_directory
            }
        };
        let message = Import {
            root: FsProvider::create_uri(target.parent().unwrap_or(&target))
                .to_string()
                .into(),
            files: files
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .into(),
            ingame_directory: ingame_directory.as_str().into(),
            port: self.message_hook.port,
        };
        let root = FsProvider::create_uri(target.parent().unwrap_or(&target));
        let count = runtime.block_on(async {
            let builder = self
                .daemon
                .start_builder(root, Rc::new(DeployLog::new(self.report)))
                .await?;

            builder
                .import(&message)
                .await
                .map_err(|failure| Failure::build(&failure))
        })?;

        let place = match SourceMapIndex::read_from(&target).ok().flatten() {
            Some(index) => format!(
                "where the build placed them, the built files in {}",
                index.ingame_directory
            ),
            None => format!("in {ingame_directory}"),
        };

        self.report
            .print_progress(format!("Import done. {count} files available {place}."));

        Ok(())
    }
}
