use std::path::{Path, PathBuf};

use clap::Args;
use greybel_documents::PathResolution;
use greybel_documents_fs_provider::FsProvider;

use super::CommandRuntime;
use super::options::ProjectOptions;
use crate::report::{Failure, Report};

#[derive(Debug, Args)]
pub struct PackCommand {
    #[command(flatten)]
    project: ProjectOptions,
    /// Folder the upload files go to, below their in-game asset path [default: greybel.json's build output folder].
    output: Option<PathBuf>,
    /// DEFLATE level of every entry, 0 (stored) to 9 (smallest) [default: each entry's `level`].
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=9))]
    level: Option<u8>,
    #[command(flatten)]
    report: Report,
}

impl PackCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let project = self.project.current_project()?;

        if project.manifest.build.pack.is_empty() {
            return Err(Failure::from_input(
                "greybel.json has no build.pack entries.",
            ));
        }

        let folder = FsProvider::path(&project.folder)
            .ok_or_else(|| Failure::from_input("The project folder isn't on this computer."))?;
        let provider = FsProvider::new(
            PathResolution::new(Vec::<String>::new()).with_folders([project.folder.clone()]),
        );
        let bundle = runtime
            .block_on(project.pack(&provider, self.level))
            .map_err(|error| Failure::new("Pack error", error.to_string()))?;
        let output = self
            .output
            .clone()
            .unwrap_or_else(|| folder.join(&project.manifest.build.output));

        for part in &bundle.parts {
            let path = project
                .pack_output_path(part)
                .unwrap_or_else(|| part.path.clone());

            Self::write(&output.join(path), &part.content)?;
        }

        for module in &bundle.modules {
            Self::write(&folder.join(&module.path), &module.content)?;
            self.report.print_progress(format!(
                "{}: {} in {} upload files of {} characters; {} written.",
                module.output,
                module.describe_contents(),
                module.part_count,
                module.character_count,
                module.path
            ));
        }

        self.report
            .print_progress(format!("Upload files written to {}.", output.display()));

        Ok(())
    }

    fn write(path: &Path, content: &str) -> Result<(), Failure> {
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, content))
            .map_err(|error| {
                Failure::new(
                    "Output error",
                    format!("Can't write {}: {error}", path.display()),
                )
            })
    }
}
