use std::collections::BTreeMap;
use std::fmt::Write as _;

use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Exit, LaunchFailure};
use greybel_runtime_client::{RuntimeWorld, WorldService, WorldServiceFailure, WorldSize};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::program::Program;
use crate::server::request::{
    LaunchFailureText, OptionalText, RequestError, RequestProject, SourceDocument,
    into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum WorldError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error("`lan_ip` needs `ip`, the public address of its network.")]
    MissingNetwork,
    #[error(transparent)]
    Service(#[from] WorldServiceFailure),
    #[error("saved worlds are unavailable for an explicitly addressed or private world")]
    Unavailable,
}

into_tool_contents!(WorldError);

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum WorldAction {
    /// Describes a world.
    #[default]
    Inspect,
    /// Lists saved worlds and running servers.
    List,
    /// Deletes the saved world of `seed`.
    Delete,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WorldRequest {
    /// What to do; default `inspect`.
    #[serde(default)]
    pub action: WorldAction,
    /// Simulated-world seed text; defaults to the current folder's project `run.seed`, else `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Public IP of a network to describe; without it, the player's computer and the networks generated so far.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub ip: Option<String>,
    /// LAN IP of a computer in the network `ip` to describe: its users, ports, processes and files.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub lan_ip: Option<String>,
    /// Maximum number of networks or files to list: default 30, from 1 to 500.
    pub limit: Option<u32>,
    /// Folder or file to list, to a depth of three folders, on the computer `ip` and `lan_ip` name, else on the
    /// player's.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// For `delete`, stops the seed's running world server first, interrupting programs running in it.
    #[serde(default)]
    pub stop: bool,
}

impl WorldRequest {
    const DEFAULT_LIMIT: u32 = 30;
    const INSPECTOR: &str = include_str!("inspector.src");
    const MAX_LIMIT: u32 = 500;
}

#[tool_router(router = world_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Describes the simulated world of a seed: the player's computer and networks, a network by `ip`, a computer by `ip` and `lan_ip`, or files below `path`; `action` lists or deletes saved worlds."
    )]
    async fn world(
        &self,
        Parameters(params): Parameters<WorldRequest>,
    ) -> Result<String, WorldError> {
        match params.action {
            WorldAction::Inspect => {}
            WorldAction::List => return self.list_worlds().await,
            WorldAction::Delete => return self.delete_world(params).await,
        }

        let mode = match (&params.ip, &params.lan_ip) {
            (None, None) if params.path.is_some() => "files",
            (None, None) => "overview",
            (Some(_), None) => "network",
            (Some(_), Some(_)) => "computer",
            (None, Some(_)) => return Err(WorldError::MissingNetwork),
        };
        let limit = params
            .limit
            .unwrap_or(WorldRequest::DEFAULT_LIMIT)
            .clamp(1, WorldRequest::MAX_LIMIT);
        let source = SourceDocument::Code(WorldRequest::INSPECTOR.to_owned()).into_documents();
        let mut project = RequestProject::open(&source.0, None)?;

        project.set_run(
            params.seed,
            Some(vec![
                mode.to_owned(),
                params.ip.unwrap_or_default(),
                params.lan_ip.unwrap_or_default(),
                limit.to_string(),
                params.path.unwrap_or_default(),
            ]),
        );

        let program = Program::new(
            &project,
            source,
            LaunchTarget::Simulation,
            BTreeMap::default(),
            Vec::new(),
            false,
        );
        let timeout = Program::MAX_TIMEOUT;
        let outcome = program.run(&self.runtime, timeout).await;

        let summary = outcome
            .format_summary(timeout)
            .map_err(|failure| WorldError::Launch {
                failure: failure.clone(),
            })?;

        match outcome.exit {
            Ok(Exit::Completion) => Ok(outcome.screen),
            _ => Ok(format!("{summary}\n\n{}", outcome.screen)),
        }
    }

    async fn list_worlds(&self) -> Result<String, WorldError> {
        let descriptions = self.world_service()?.list().await?;
        let mut output = String::from("SEED\tSIZE\tLAST USED\tRUNNING\tFILE\n");

        for description in descriptions {
            let world = description.world;

            writeln!(
                output,
                "{}\t{}\t{}\t{}\t{}",
                world.seed,
                WorldSize::new(world.size),
                world.last_used,
                if description.is_active { "yes" } else { "no" },
                world.file
            )
            .expect("a string is written");
        }

        Ok(output)
    }

    async fn delete_world(&self, params: WorldRequest) -> Result<String, WorldError> {
        let source = SourceDocument::Code(String::new()).into_documents();
        let mut project = RequestProject::open(&source.0, None)?;

        project.set_run(params.seed, None);

        let seed = project.manifest.run.seed.clone();

        self.world_service()?.delete(&seed, params.stop).await?;

        Ok(format!("The saved world of seed \"{seed}\" was deleted."))
    }

    fn world_service(&self) -> Result<&WorldService, WorldError> {
        match &self.runtime.world {
            RuntimeWorld::Service(world) => Ok(world),
            RuntimeWorld::Private(_) | RuntimeWorld::Address(_) => Err(WorldError::Unavailable),
        }
    }
}
