use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use greybel_documents::PathResolution;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::Project;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{OptionalText, RequestError, RequestProject, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum PackToolError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{0}")]
    Pack(String),
    #[error("{} has no build.pack entries.", Project::FILE_NAME)]
    NoEntry,
    #[error("Can't write {path}: {reason}")]
    Write { path: String, reason: String },
}

into_tool_contents!(PackToolError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PackRequest {
    /// The project: the folder of its `greybel.json`, or that file; defaults to the current folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub project: Option<String>,
    /// DEFLATE level of every entry, 0 (stored) to 9 (smallest); defaults to each entry's `level`.
    pub level: Option<u8>,
    /// Folder the upload files go to, below their in-game asset path; defaults to the project's build output folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub output: Option<String>,
    /// Project `greybel.json` profile; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

#[tool_router(router = pack_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Packs the PNG images of a project's `build.pack` entries into upload files for `greybel.upload`, as a build does, rewrites each entry's generated module and reports the images, files and characters."
    )]
    async fn pack(
        &self,
        Parameters(params): Parameters<PackRequest>,
    ) -> Result<String, PackToolError> {
        if params.level.is_some_and(|level| level > 9) {
            return Err(PackToolError::Pack(
                "`level` is 0 (stored) to 9 (smallest).".to_owned(),
            ));
        }

        let location = match &params.project {
            Some(project) => PathBuf::from(project),
            None => std::env::current_dir().unwrap_or_default(),
        };
        let manifest = if location.is_dir() {
            location.join(Project::FILE_NAME)
        } else {
            location
        };
        let project = RequestProject::open(
            &FsProvider::create_uri(&manifest),
            params.profile.as_deref(),
        )?;

        if project.manifest.build.pack.is_empty() {
            return Err(PackToolError::NoEntry);
        }

        let folder = FsProvider::path(&project.folder).unwrap_or_default();
        let provider = FsProvider::new(
            PathResolution::new(Vec::<String>::new()).with_folders([project.folder.clone()]),
        );
        let bundle = project
            .pack(&provider, params.level)
            .await
            .map_err(|error| PackToolError::Pack(error.to_string()))?;
        let output = params.output.map_or_else(
            || folder.join(&project.manifest.build.output),
            PathBuf::from,
        );
        let mut text = String::new();

        for part in &bundle.parts {
            let path = project
                .pack_output_path(part)
                .unwrap_or_else(|| part.path.clone());

            Self::write_pack_file(&output.join(path), &part.content)?;
        }

        for module in &bundle.modules {
            Self::write_pack_file(&folder.join(&module.path), &module.content)?;

            let _ = writeln!(
                text,
                "{}: {} in {} upload files of {} characters; {} rewritten.",
                module.output,
                module.describe_contents(),
                module.part_count,
                module.character_count,
                module.path
            );
        }

        let _ = write!(
            text,
            "Upload files written to {}. A build writes them with the assets and uploads them with `in_game` runs and deployments.",
            output.display()
        );

        Ok(text)
    }
}

impl Server {
    fn write_pack_file(path: &Path, content: &str) -> Result<(), PackToolError> {
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, content))
            .map_err(|error| PackToolError::Write {
                path: path.display().to_string(),
                reason: error.to_string(),
            })
    }
}
