mod game_queue;
mod instruction_text;
mod program;
mod request;
mod tools;
mod toolset;

use std::rc::Rc;

use game_queue::GameQueue;
use greybel_builder::protocol::BuildFailure;
use greybel_builder_client::{BuilderClient, DeployReport};
use greybel_doctor::DoctorOptions;
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_project::LaunchTarget;
use instruction_text::InstructionText;
pub use program::RuntimeEnvironment;
use program::ServerRuntime;
use request::{ArgumentCheck, EnumSchema, RequestError};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData, GetSkillRequestParams,
    GetSkillResult, Implementation, ListResourcesResult, ListSkillsResult, PaginatedRequestParams,
    ReadResourceRequestParams, ReadResourceResponse, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt as _, tool_handler};
use tools::SessionTable;
pub use toolset::{ToolSelection, Toolset};

use crate::skills::SkillLibrary;

#[derive(Debug, Clone)]
pub struct ServerOptions {
    pub tools: ToolSelection,
    pub allow_game: bool,
    pub port: u16,
    pub version: &'static str,
    pub runtime: RuntimeEnvironment,
    pub doctor: DoctorOptions,
}

#[derive(Clone)]
pub struct Server {
    options: ServerOptions,
    runtime: Rc<ServerRuntime>,
    sessions: SessionTable,
    game_queue: GameQueue,
    tool_router: ToolRouter<Self>,
    instructions: String,
}

impl Server {
    #[must_use]
    pub fn new(options: ServerOptions) -> Self {
        let mut tool_router = ToolRouter::new();

        for set in options.tools.sets() {
            tool_router += Self::create_router(set);
        }

        if options.allow_game {
            tool_router += Self::import_router();
            tool_router += Self::game_router();
        }

        for route in tool_router.map.values_mut() {
            let mut schema = (*route.attr.input_schema).clone();

            EnumSchema::rewrite(&mut schema);
            ArgumentCheck::open_objects(&mut schema);
            route.attr.input_schema = std::sync::Arc::new(schema);
        }

        Self {
            runtime: Rc::new(ServerRuntime::new(options.runtime.clone())),
            instructions: InstructionText::create(&options.tools, options.allow_game),
            options,
            sessions: SessionTable::default(),
            game_queue: GameQueue::default(),
            tool_router,
        }
    }

    fn create_router(set: Toolset) -> ToolRouter<Self> {
        match set {
            Toolset::Code => {
                Self::api_router()
                    + Self::guide_router()
                    + Self::check_router()
                    + Self::code_router()
                    + Self::transform_router()
            }
            Toolset::Build => {
                Self::build_router() + Self::pack_router() + Self::source_position_router()
            }
            Toolset::Run => Self::run_router() + Self::benchmark_router(),
            Toolset::Session => Self::session_router(),
            Toolset::World => Self::world_router(),
            Toolset::Setup => Self::doctor_router(),
        }
    }

    pub async fn call_once(
        self,
        name: String,
        arguments: serde_json::Map<String, serde_json::Value>,
    ) -> Result<CallToolResult, String> {
        let (client_transport, server_transport) = tokio::io::duplex(1 << 20);
        let server_task = tokio::task::spawn_local(async move {
            if let Ok(service) = self.serve(tokio::io::split(server_transport)).await {
                let _ = service.waiting().await;
            }
        });
        let client = ().serve(client_transport).await.map_err(|error| error.to_string())?;
        let result = client
            .call_tool(CallToolRequestParams::new(name).with_arguments(arguments))
            .await
            .map_err(|error| error.to_string());

        let _ = client.cancel().await;

        server_task.abort();

        result
    }

    async fn start_builder(
        &self,
        root: Uri,
        report: Rc<dyn DeployReport>,
    ) -> Result<BuilderClient, BuildFailure> {
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([root]));

        BuilderClient::start(&self.runtime.launcher, documents, report)
            .await
            .map_err(|error| BuildFailure::Unreachable {
                message: error.to_string(),
            })
    }

    fn resolve_place(&self, in_game: bool) -> Result<LaunchTarget, RequestError> {
        if !in_game {
            return Ok(LaunchTarget::Simulation);
        }

        if !self.options.allow_game {
            return Err(RequestError::GameAccess);
        }

        Ok(LaunchTarget::Game {
            port: self.options.port,
        })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if let (Some(tool), Some(arguments)) = (
            self.tool_router.get(&request.name),
            request.arguments.as_ref(),
        ) {
            ArgumentCheck::new(&tool.input_schema)
                .verify(arguments)
                .map_err(|message| ErrorData::invalid_params(message, None))?;
        }

        let turn = if GameQueue::requires_queue(&request.name, request.arguments.as_ref()) {
            Some(self.game_queue.enter(&request.name).await)
        } else {
            None
        };
        let mut response = self
            .tool_router
            .call(ToolCallContext::new(self, request, context))
            .await?;

        if let Some(turn) = turn {
            turn.complete(&mut response);
        }

        Ok(response)
    }

    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_skills()
            .build();

        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new("greybel", self.options.version))
            .with_instructions(self.instructions.clone())
    }

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        Ok(ListSkillsResult::with_all_items(
            SkillLibrary::create_mcp_skills(),
        ))
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        SkillLibrary::create_mcp_skills()
            .into_iter()
            .find(|skill| skill.uri == request.uri)
            .map(GetSkillResult::new)
            .ok_or_else(|| {
                ErrorData::invalid_params(format!("unknown skill {}", request.uri), None)
            })
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(
            SkillLibrary::create_manifest_resources(),
        ))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        SkillLibrary::read(&request.uri)
            .map(Into::into)
            .ok_or_else(|| ErrorData::resource_not_found(request.uri, None))
    }
}
