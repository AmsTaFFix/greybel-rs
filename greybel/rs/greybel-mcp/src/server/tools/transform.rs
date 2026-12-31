use std::rc::Rc;

use greybel_builder::protocol::{BuildFailure, Transform};
use greybel_documents_fs_provider::FsProvider;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{
    BuildFailureText, OptionalText, OutputMode, RequestError, RequestProject, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum TransformError {
    #[error("{source}")]
    CodePath {
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", BuildFailureText(failure))]
    Transform { failure: BuildFailure },
}

into_tool_contents!(TransformError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TransformRequest {
    /// GreyScript source code.
    pub code: String,
    /// Output mode, as `build.mode` in `greybel.json`; defaults to the current folder's `greybel.json`.
    pub mode: Option<OutputMode>,
    /// Lets shortened names use an expanded set that includes non-ASCII characters; defaults to the project setting.
    pub obfuscation: Option<bool>,
    /// Names preserved during uglification; defaults to the project setting.
    pub excluded_names: Option<Vec<String>>,
    /// Current-folder `greybel.json` profile for build settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
}

#[tool_router(router = transform_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Transforms GreyScript code without imports into the output `mode` with the current folder's `greybel.json` settings."
    )]
    async fn transform(
        &self,
        Parameters(params): Parameters<TransformRequest>,
    ) -> Result<String, TransformError> {
        let mut project = RequestProject::open(
            &FsProvider::read_current_folder()
                .join_path(&["code.src"])
                .map_err(|error| TransformError::CodePath {
                    source: Box::new(error),
                })?,
            params.profile.as_deref(),
        )?;

        project.set_output_mode(params.mode);

        let build = &mut project.manifest.build;

        if let Some(obfuscation) = params.obfuscation {
            build.obfuscation = obfuscation;
        }

        if let Some(names) = params.excluded_names {
            build.excluded_namespaces = names;
        }

        let builder = self
            .start_builder(project.folder.clone(), Rc::new(()))
            .await
            .map_err(|failure| TransformError::Transform { failure })?;

        builder
            .transform(&Transform {
                code: params.code.into(),
                transpile: project.transpile_settings(),
            })
            .await
            .map_err(|failure| TransformError::Transform { failure })
    }
}
