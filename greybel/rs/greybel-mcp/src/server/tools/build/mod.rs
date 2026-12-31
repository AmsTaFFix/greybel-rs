mod output;

use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;

use greybel_builder::SourceMapIndex;
use greybel_builder::protocol::BuildFailure;
use greybel_documents_fs_provider::FsProvider;
use output::{BuildOutput, WriteError};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{
    BuildFailureText, OptionalText, OutputMode, ProgramSelection, RequestError, RequestProject,
    into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum BuildError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", BuildFailureText(failure))]
    Build { failure: BuildFailure },
    #[error("{0}")]
    Write(#[from] WriteError),
    #[error("{0}")]
    ModuleWrite(String),
}

into_tool_contents!(BuildError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BuildSplitRequest {
    /// Enables or disables splitting, overriding `build.split.active`.
    pub active: bool,
    /// Maximum UTF-16 characters per output part, from 1,000 to 160,000; defaults to `build.split.maxChars`.
    #[serde(rename = "maxChars")]
    pub max_chars: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BuildRequest {
    /// What to build: a file at `path`, or a `project`'s `entry`, or with no `entry` all of its `entries`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Output mode, as `build.mode` in `greybel.json`; defaults to the project's.
    pub mode: Option<OutputMode>,
    /// In-game build folder used when `import_into_game` imports `output`; defaults to `build.ingameDirectory`, else
    /// `/root/`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub ingame_directory: Option<String>,
    /// Includes installer scripts that recreate the build in-game; defaults to the project setting, enabled.
    pub installer: Option<bool>,
    /// Split output settings, overriding `build.split` of `greybel.json`, also for a single file without a project.
    pub split: Option<BuildSplitRequest>,
    /// Output folder for the built files and their source maps; without it the result returns their code.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub output: Option<String>,
    /// Lists every asset and installer script with its size instead of a summary.
    #[serde(default)]
    pub list_files: bool,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

#[tool_router(router = build_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Builds a GreyScript file, or a project's entries, with their imports, assets and packs for Grey Hack, and writes them to `output` or returns their code, with each file's size against the 160,000-character limit."
    )]
    async fn build(
        &self,
        Parameters(params): Parameters<BuildRequest>,
    ) -> Result<String, BuildError> {
        let entries = params.source.into_files()?;
        let mut project = RequestProject::open(&entries[0], params.profile.as_deref())?;

        project.set_output_mode(params.mode);

        let build = &mut project.manifest.build;

        if let Some(directory) = params.ingame_directory {
            build.ingame_directory = directory;
        }

        if let Some(installer) = params.installer {
            build.installer.active = installer;
        }

        if let Some(split) = params.split {
            build.split.active = split.active;

            if let Some(max_chars) = split.max_chars {
                build.split.max_chars = max_chars;
            }
        }

        let message = project.build(&entries, None);
        let builder = self
            .start_builder(project.folder.clone(), Rc::new(()))
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let result = builder
            .build(&message)
            .await
            .map_err(|failure| BuildError::Build { failure })?;
        let ingame_directory = result.source_map_index.as_ref().map_or_else(
            || project.manifest.build.ingame_directory.clone(),
            |file| {
                SourceMapIndex::decode_output_file(file)
                    .expect("the builder writes a valid source map index")
                    .ingame_directory
            },
        );
        let output = BuildOutput {
            files: &result.files,
            installers: &result.installer,
            source_map_index: result.source_map_index.as_ref(),
            size_violations: result.size_violations.as_deref().unwrap_or_default(),
            ingame_directory,
            has_auto_compile: project.manifest.build.auto_compile,
            assets: result.assets.as_deref().unwrap_or_default(),
            asset_folder: project.asset_ingame_folder(),
            build_directory: project.manifest.build.ingame_directory.clone(),
            environment: RequestProject::describe_variables(&project.build_variables, "build"),
            is_file_list_complete: params.list_files,
        };

        let mut module_notes = String::new();
        let bundle_module = project
            .manifest
            .build
            .assets
            .bundle
            .as_ref()
            .map(|bundle| bundle.module.as_str());

        for file in result.modules.as_deref().unwrap_or_default() {
            let path = FsProvider::path(&project.folder)
                .unwrap_or_default()
                .join(&file.path);

            path.parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, &file.code))
                .map_err(|error| {
                    BuildError::ModuleWrite(format!("Can't write {}: {error}", path.display()))
                })?;

            let setting = if bundle_module == Some(file.path.as_ref()) {
                "build.assets.bundle"
            } else {
                "build.pack"
            };
            let _ = writeln!(module_notes, "Rewrote the {setting} module {}.", file.path);
        }

        let text = match params.output {
            Some(folder) => output.write_to(Path::new(&folder))?,
            None => output.present_without_folder(&project.folder)?,
        };

        Ok(format!(
            "{module_notes}{}{}{}{}{text}",
            output.size_warnings(),
            output.destination_note(),
            output.asset_note(),
            output
                .environment
                .as_ref()
                .map(|environment| format!("{environment}\n"))
                .unwrap_or_default()
        ))
    }
}
