use std::path::{Path, PathBuf};
use std::rc::Rc;

use clap::Args;
use greybel_builder::StaleOutput;
use greybel_builder::protocol::BuiltFile;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::Project;

use super::CommandRuntime;
use super::options::{
    DaemonOptions, MessageHook, ProjectOptions, SourceOptions, Transpilation, VariableOptions,
};
use crate::report::{DeployLog, Failure, Report};

const GLOB_CHARACTERS: &[char] = &['*', '?', '[', '{'];

#[derive(Debug, Args)]
pub struct BuildCommand {
    #[command(flatten)]
    project: ProjectOptions,
    /// File to build, or a glob pattern matching the files to build [default: greybel.json's entries].
    filepath: Option<String>,
    /// Folder the build goes to [default: greybel.json's folder, or the current one].
    output: Option<PathBuf>,
    #[command(flatten)]
    sources: SourceOptions,
    #[command(flatten)]
    variables: VariableOptions,
    #[command(flatten)]
    transpilation: Transpilation,
    /// Folder in the game the build runs from [default: /root/].
    #[arg(long = "ingame-directory")]
    ingame_directory: Option<String>,
    /// Generate installer files that recreate builds containing at least one `import_code` in the game.
    #[arg(short = 'i', long)]
    installer: bool,
    /// Do not generate installer files.
    #[arg(long = "no-installer", conflicts_with = "installer")]
    no_installer: bool,
    /// Maximum characters per installer file; longer installers are split [default: 160000].
    #[arg(long = "max-chars")]
    max_chars: Option<u32>,
    /// Compile the build in the game and delete its files after compilation.
    #[arg(long = "auto-compile")]
    auto_compile: bool,
    /// Do not compile the build in the game.
    #[arg(long = "no-auto-compile", conflicts_with = "auto_compile")]
    no_auto_compile: bool,
    /// Allow the compiled program to import code at runtime during in-game compilation.
    #[arg(long = "allow-import")]
    allow_import: bool,
    /// Create the build in Grey Hack using its message hook.
    #[arg(long = "create-ingame")]
    create_ingame: bool,
    #[command(flatten)]
    message_hook: MessageHook,
    /// Write build files directly into the output folder instead of greybel.json's build output (`build`) subfolder.
    #[arg(long = "disable-build-folder")]
    disable_build_folder: bool,
    /// Name of the built entry file, for a build of one file.
    #[arg(
        long = "output-filename",
        alias = "outputFilename",
        value_name = "NAME"
    )]
    output_filename: Option<String>,
    #[command(flatten)]
    daemon: DaemonOptions,
    #[command(flatten)]
    report: Report,
}

impl BuildCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let (project, entries) = self.entries()?;
        let mut project = self.configure_project(project);

        if project.manifest.build.output_name.is_some() && entries.len() > 1 {
            return Err(Failure::from_input(
                "The output filename names the build of one file only.",
            ));
        }

        self.variables.apply(&mut project.build_variables)?;

        let message = project.build(
            &entries,
            self.create_ingame.then_some(self.message_hook.port),
        );
        let root = project
            .root
            .clone()
            .unwrap_or_else(FsProvider::read_current_folder);
        let result = runtime.block_on(async {
            let builder = self
                .daemon
                .start_builder(root, Rc::new(DeployLog::new(self.report)))
                .await?;

            builder
                .build(&message)
                .await
                .map_err(|failure| Failure::build(&failure))
        })?;
        let output = self.output_folder(&project)?;

        let folder = BuildOutputFolder(&output);

        folder.write(&result.files)?;
        folder.write(&result.installer)?;
        folder.write(result.source_map_index.as_slice())?;
        folder.write(result.assets.as_deref().unwrap_or_default())?;

        if let Some(line) = folder.remove_stale(
            &result.installer,
            result.assets.as_deref().unwrap_or_default(),
        )? {
            self.report.print_progress(line);
        }

        if let Some(project_folder) = FsProvider::path(&project.folder) {
            BuildOutputFolder(&project_folder)
                .write(result.modules.as_deref().unwrap_or_default())?;
        }

        if self.create_ingame {
            self.report.print_progress(format!(
                "Created the build in Grey Hack in {}.",
                project.manifest.build.ingame_directory
            ));
        }

        self.report
            .print_progress(format!("Build done. Available in {}.", output.display()));

        Ok(())
    }

    fn entries(&self) -> Result<(Project, Vec<Uri>), Failure> {
        let Some(pattern) = &self.filepath else {
            let project = self.project.current_project()?;
            let entries = project.entries();

            if entries.is_empty() {
                return Err(Failure::from_input(
                    "Name the files to build, or the entries of greybel.json.",
                ));
            }

            return Ok((project, entries));
        };
        let entries = EntryPattern(pattern).files();
        let Some(first) = entries.first() else {
            return Err(Failure::from_input(format!("No files match {pattern}.")));
        };

        Ok((self.project.open_project(first)?, entries))
    }

    fn configure_project(&self, mut project: Project) -> Project {
        let manifest = &mut project.manifest;

        self.sources.apply(manifest);
        self.transpilation.apply(manifest);

        let build = &mut manifest.build;

        if let Some(directory) = &self.ingame_directory {
            build.ingame_directory.clone_from(directory);
        }

        if self.installer || self.no_installer {
            build.installer.active = self.installer;
        }

        if let Some(max_chars) = self.max_chars {
            build.installer.max_chars = max_chars;
        }

        if self.auto_compile || self.no_auto_compile {
            build.auto_compile = self.auto_compile;
        }

        if self.allow_import {
            build.installer.allow_import = true;
            build.deploy.allow_import = true;
        }

        if self.output_filename.is_some() {
            build.output_name.clone_from(&self.output_filename);
        }

        project
    }

    fn output_folder(&self, project: &Project) -> Result<PathBuf, Failure> {
        let folder = match &self.output {
            Some(output) => output.clone(),
            None => project
                .root
                .as_ref()
                .and_then(FsProvider::path)
                .unwrap_or_else(|| PathBuf::from(".")),
        };

        if self.disable_build_folder {
            return Ok(folder);
        }

        let output = folder.join(&project.manifest.build.output);

        if output.exists() {
            std::fs::remove_dir_all(&output).map_err(|error| {
                Failure::new(
                    "Output error",
                    format!("Can't replace {}: {error}", output.display()),
                )
            })?;
        }

        Ok(output)
    }
}

struct EntryPattern<'a>(&'a str);

impl EntryPattern<'_> {
    fn files(&self) -> Vec<Uri> {
        let path = Path::new(self.0);
        let glob_start = path.components().position(|component| {
            component
                .as_os_str()
                .to_string_lossy()
                .contains(GLOB_CHARACTERS)
        });
        let Some(glob_start) = glob_start else {
            return if path.is_file() {
                vec![FsProvider::create_uri(path)]
            } else {
                Vec::new()
            };
        };
        let folder: PathBuf = path.components().take(glob_start).collect();
        let glob = path
            .components()
            .skip(glob_start)
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");

        FsProvider::find_in(&folder, &glob)
    }
}

struct BuildOutputFolder<'a>(&'a Path);

impl BuildOutputFolder<'_> {
    fn remove_stale(
        &self,
        installers: &[BuiltFile],
        assets: &[BuiltFile],
    ) -> Result<Option<String>, Failure> {
        let output_error = |error: std::io::Error| Failure::new("Output error", error.to_string());
        let stale = StaleOutput::find(self.0, installers, assets).map_err(output_error)?;

        stale.remove().map_err(output_error)?;

        Ok(stale.describe(self.0))
    }

    fn write(&self, files: &[BuiltFile]) -> Result<(), Failure> {
        for file in files {
            let path = self.0.join(&file.path);

            path.parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, &file.code))
                .map_err(|error| {
                    Failure::new(
                        "Output error",
                        format!("Can't write {}: {error}", path.display()),
                    )
                })?;
        }

        Ok(())
    }
}
