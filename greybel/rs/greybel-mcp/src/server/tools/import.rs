use std::cell::{Cell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use greybel_builder::SourceMapIndex;
use greybel_builder::protocol::{BuildFailure, DeployProgress, HookVersionNotice, Import};
use greybel_builder_client::DeployReport;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ProgressNotificationParam, ProgressToken};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::server::Server;
use crate::server::request::{
    BuildFailureText, HookVersionWarning, OptionalText, RequestError, RequestProject,
    into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum ImportError {
    #[error("{source}")]
    AbsolutePath {
        _path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("There are no files at {path}.")]
    NoFile { path: String },
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", BuildFailureText(failure))]
    Import { failure: BuildFailure },
}

into_tool_contents!(ImportError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ImportRequest {
    /// File or folder path whose contents are imported unchanged.
    pub path: String,
    /// Destination folder in-game; defaults to the project setting, `/root/`. A build's output folder ignores it.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub ingame_directory: Option<String>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

#[tool_router(router = import_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Imports a file or folder unchanged into Grey Hack through the message hook, in single-player or multiplayer; a `build` output folder goes where the build placed it, so the program compiles in the game."
    )]
    async fn import_into_game(
        &self,
        Parameters(params): Parameters<ImportRequest>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, ImportError> {
        let target = std::path::absolute(Path::new(&params.path)).map_err(|source| {
            ImportError::AbsolutePath {
                _path: PathBuf::from(&params.path),
                source,
            }
        })?;
        let files = FsProvider::files(&target);

        if files.is_empty() {
            return Err(ImportError::NoFile { path: params.path });
        }

        let build = BuildPlacement::read(&target, &files);
        let note = build
            .as_ref()
            .and_then(|build| build.describe_ignored_directory(params.ingame_directory.as_deref()));
        let ingame_directory = match params.ingame_directory {
            Some(directory) => directory,
            None => RequestProject::open(&files[0], params.profile.as_deref())?
                .manifest
                .build
                .ingame_directory
                .clone(),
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
            port: self.options.port,
        };
        let (notifications, mut queue) = unbounded_channel();
        let report = Rc::new(ImportReport {
            warning: RefCell::new(None),
            progress: RefCell::new(
                context
                    .meta
                    .get_progress_token()
                    .map(|token| (token, notifications)),
            ),
            step: Cell::new(0),
        });
        let root = FsProvider::create_uri(target.parent().unwrap_or(&target));
        let import = async {
            let count = match self
                .start_builder(root, Rc::clone(&report) as Rc<dyn DeployReport>)
                .await
            {
                Ok(builder) => builder.import(&message).await,
                Err(failure) => Err(failure),
            };

            report.progress.take();

            (count, report.warning.take())
        };
        let forward_notifications = async {
            while let Some(notification) = queue.recv().await {
                let _ = context.peer.notify_progress(notification).await;
            }
        };
        let ((count, warning), ()) = tokio::join!(import, forward_notifications);
        let count = count.map_err(|failure| ImportError::Import { failure })?;

        let noun = if count == 1 { "file" } else { "files" };
        let summary = match &build {
            Some(build) => build.describe(count, &params.path),
            None => format!("Imported {count} {noun} into {ingame_directory}."),
        };
        let note = note.map(|note| format!("\n{note}")).unwrap_or_default();
        let warning = warning
            .map(|warning| format!("\n{warning}"))
            .unwrap_or_default();

        Ok(format!("{summary}{note}{warning}"))
    }
}

struct BuildPlacement {
    index: SourceMapIndex,
    other_count: usize,
}

impl BuildPlacement {
    fn read(target: &Path, files: &[Uri]) -> Option<Self> {
        let index = SourceMapIndex::read_from(target).ok().flatten()?;
        let other_count = files
            .iter()
            .filter_map(FsProvider::path)
            .filter_map(|file| {
                file.strip_prefix(target)
                    .ok()
                    .map(|path| path.to_string_lossy().replace('\\', "/"))
            })
            .filter(|path| !SourceMapIndex::is_index_file(path) && !index.files.contains_key(path))
            .count();

        Some(Self { index, other_count })
    }

    fn build_directory(&self) -> &str {
        self.index
            .build_directory
            .as_deref()
            .unwrap_or(&self.index.ingame_directory)
    }

    fn describe(&self, count: u32, path: &str) -> String {
        let noun = if count == 1 { "file" } else { "files" };
        let others = match self.other_count {
            0 => String::new(),
            1 => format!(", and 1 other file into {}", self.build_directory()),
            other_count => format!(
                ", and {other_count} other files into {}",
                self.build_directory()
            ),
        };

        format!(
            "Imported {count} {noun} of the build output folder {path} where the build placed them: its program files \
             into {}, where their `import_code` paths point{others}.",
            self.index.ingame_directory
        )
    }

    fn describe_ignored_directory(&self, directory: Option<&str>) -> Option<String> {
        let directory = directory?;

        (directory.trim_end_matches('/') != self.build_directory()).then(|| {
            format!(
                "`ingame_directory` {directory} doesn't apply to a build output folder; build with `ingame_directory` \
                 to choose its folder."
            )
        })
    }
}

struct ImportReport {
    warning: RefCell<Option<HookVersionWarning>>,
    progress: RefCell<Option<(ProgressToken, UnboundedSender<ProgressNotificationParam>)>>,
    step: Cell<u32>,
}

impl DeployReport for ImportReport {
    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        *self.warning.borrow_mut() = Some(HookVersionWarning {
            version: notice.version.to_string(),
            target_version: notice.target_version.to_string(),
        });
    }

    fn report_progress(&self, progress: &DeployProgress<'_>) {
        let queue = self.progress.borrow();
        let Some((token, notifications)) = queue.as_ref() else {
            return;
        };
        let step = self.step.get() + 1;

        self.step.set(step);

        let _ = notifications.send(
            ProgressNotificationParam::new(token.clone(), f64::from(step))
                .with_message(progress.to_string()),
        );
    }
}
