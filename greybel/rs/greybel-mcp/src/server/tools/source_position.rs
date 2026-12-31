use std::path::{Path, PathBuf};

use greybel_builder::SourceMapIndex;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::Project;
use greyhack_behaviour::parse_import_paths;
use path_slash::PathExt as _;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{OptionalText, RequestProject, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum SourcePositionError {
    #[error(
        "No `{}` was found for {file}: build with `build` and `output`, or give the build's `output` folder.",
        SourceMapIndex::FILE_NAME
    )]
    NoIndex { file: String },
    #[error("Can't read {}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("The build in {} has no file {file}; its files are {}.", folder.display(), files.join(", "))]
    UnknownFile {
        folder: PathBuf,
        file: String,
        files: Vec<String>,
    },
}

into_tool_contents!(SourcePositionError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SourcePositionRequest {
    /// The built file: its path, such as `build/main.src`, or its in-game path, such as `/root/main.src`.
    pub file: String,
    /// One-based line of the built file, such as the line of a game error.
    pub line: u32,
    /// Build output folder with `.greybel-source-maps.json`; defaults to a local `file`'s folder or above it, else
    /// the project's `build.output`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub output: Option<String>,
}

struct OutputFolder {
    folder: PathBuf,
    index: SourceMapIndex,
}

#[tool_router(router = source_position_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Translates a line of a built file, such as one a game error names, back to the source file and line, with the source map `build` writes into its `output` folder."
    )]
    async fn source_position(
        &self,
        Parameters(params): Parameters<SourcePositionRequest>,
    ) -> Result<String, SourcePositionError> {
        let output = OutputFolder::find(&params.file, params.output.as_deref())?;
        let file = output.resolve_file_path(&params.file)?;

        let source_map = output.index.find_source_map(&file);
        let Some(location) = source_map.as_ref().and_then(|map| map.locate(params.line)) else {
            if let Some(part) = output.find_split_import(&file, params.line) {
                return Ok(format!(
                    "Line {} of {file} is a generated import of part {part}.",
                    params.line
                ));
            }

            return Ok(format!(
                "Line {} of {file} has no source line: Greybel generated it, such as an import header or a \
                 lowered syntax feature, or the file has fewer lines.",
                params.line
            ));
        };
        let source = Uri::parse(location.source).map_or_else(
            |_| location.source.to_owned(),
            |uri| FsProvider::display_path(&uri),
        );
        let text = Uri::parse(location.source)
            .ok()
            .and_then(|uri| FsProvider::text(&uri))
            .and_then(|text| {
                text.lines()
                    .nth(location.line.saturating_sub(1) as usize)
                    .map(str::to_owned)
            });
        let mut reply = format!(
            "Line {} of {file} comes from {source}:{}.",
            params.line, location.line
        );

        if let Some(text) = text {
            reply.push_str("\n\n");
            reply.push_str(text.trim_end());
        }

        Ok(reply)
    }
}

impl OutputFolder {
    fn find(file: &str, output: Option<&str>) -> Result<Self, SourcePositionError> {
        let candidates: Vec<PathBuf> = match output {
            Some(output) => vec![PathBuf::from(output)],
            None => {
                let mut candidates: Vec<PathBuf> = Path::new(file)
                    .parent()
                    .filter(|_| Path::new(file).is_file())
                    .map(|folder| folder.ancestors().map(Path::to_owned).collect())
                    .unwrap_or_default();

                candidates.extend(Self::find_project_output());

                candidates
            }
        };

        for folder in candidates {
            if let Some(index) =
                SourceMapIndex::read_from(&folder).map_err(|source| SourcePositionError::Read {
                    path: folder.join(SourceMapIndex::FILE_NAME),
                    source,
                })?
            {
                return Ok(Self { folder, index });
            }
        }

        Err(SourcePositionError::NoIndex {
            file: file.to_owned(),
        })
    }

    fn find_project_output() -> Option<PathBuf> {
        let current = FsProvider::read_current_folder()
            .join_path(&[Project::FILE_NAME])
            .ok()?;
        let project = RequestProject::open(&current, None).ok()?;

        project.root.as_ref()?;

        Some(PathBuf::from(project.output()?.fs_path()))
    }

    fn find_split_import(&self, file: &str, line: u32) -> Option<u32> {
        let text = std::fs::read_to_string(self.folder.join(file)).ok()?;
        let code = text.lines().nth(line.saturating_sub(1) as usize)?;
        let (stem, extension) = file.rsplit_once('.')?;

        parse_import_paths(code).ok()?.iter().find_map(|path| {
            let target = self.index.file_path(path)?;
            let (target_stem, target_extension) = target.rsplit_once('.')?;

            if target_extension != extension {
                return None;
            }

            target_stem
                .strip_prefix(stem)?
                .strip_prefix('.')?
                .parse()
                .ok()
        })
    }

    fn resolve_file_path(&self, file: &str) -> Result<String, SourcePositionError> {
        let canonicalize_path =
            |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let relative = canonicalize_path(Path::new(file))
            .strip_prefix(canonicalize_path(&self.folder))
            .ok()
            .map(|path| path.to_slash_lossy().into_owned());
        let path = relative.as_deref().unwrap_or(file);

        self.index
            .file_path(path)
            .map(str::to_owned)
            .ok_or_else(|| SourcePositionError::UnknownFile {
                folder: self.folder.clone(),
                file: file.to_owned(),
                files: self.index.files.keys().cloned().collect(),
            })
    }
}
