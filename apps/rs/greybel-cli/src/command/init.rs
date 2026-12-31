use std::path::{Path, PathBuf};

use clap::Args;
use greybel_project::{BaseManifest, Project};

use crate::report::Failure;

#[derive(Debug, Args)]
pub struct InitCommand {
    /// Project folder, created when missing; the current folder by default.
    folder: Option<PathBuf>,
    /// Entry file, relative to the project folder; repeat for several. Without one, `main.src` (or `.gs`, `.ms`) or the
    /// folder's only GreyScript file is the entry.
    #[arg(long = "entry", value_name = "FILE")]
    entries: Vec<String>,
    /// Replace an existing greybel.json.
    #[arg(long)]
    force: bool,
}

impl InitCommand {
    pub fn run(self) -> Result<(), Failure> {
        let folder = self.folder.unwrap_or_else(|| PathBuf::from("."));
        let file = folder.join(Project::FILE_NAME);

        if file.exists() && !self.force {
            return Err(Failure::from_input(format!(
                "{} already exists; add --force to replace it",
                file.display()
            )));
        }

        std::fs::create_dir_all(&folder).map_err(|error| {
            Failure::new("Init error", format!("{}: {error}", folder.display()))
        })?;

        let entries = if self.entries.is_empty() {
            Self::detect_entry(&folder)?.into_iter().collect()
        } else {
            Self::check_entries(&folder, self.entries)?
        };
        let manifest = BaseManifest::new(entries);

        std::fs::write(&file, manifest.text())
            .map_err(|error| Failure::new("Init error", format!("{}: {error}", file.display())))?;

        match manifest.entries() {
            [] => println!(
                "Created {} without an entry: list the files to build and run in `entries`.",
                file.display()
            ),
            entries => println!(
                "Created {} with the entry {}.",
                file.display(),
                entries.join(", ")
            ),
        }

        Ok(())
    }

    fn detect_entry(folder: &Path) -> Result<Option<String>, Failure> {
        let names: Vec<String> = std::fs::read_dir(folder)
            .map_err(|error| Failure::new("Init error", format!("{}: {error}", folder.display())))?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();

        Ok(BaseManifest::detect_entry(names.iter().map(String::as_str)))
    }

    fn check_entries(folder: &Path, entries: Vec<String>) -> Result<Vec<String>, Failure> {
        entries
            .into_iter()
            .map(|entry| {
                let entry = entry.replace('\\', "/");

                if folder.join(&entry).is_file() {
                    Ok(entry)
                } else {
                    Err(Failure::from_input(format!(
                        "the entry {entry} isn't a file in {}",
                        folder.display()
                    )))
                }
            })
            .collect()
    }
}
