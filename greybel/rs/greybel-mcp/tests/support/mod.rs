pub mod code;
pub mod current_directory;
pub mod example;
#[cfg(feature = "game-tests")]
pub mod game;
pub mod import;
pub mod project;
pub mod run;
pub mod session;
pub mod setup;
pub mod skills;

use std::collections::VecDeque;
use std::path::Path;

use current_directory::CurrentDirectory;
use greybel_doctor::{DoctorOptions, HookPort};
use greybel_mcp::{RuntimeEnvironment, Server, ServerOptions, ToolSelection};
use greybel_runtime_client::{RuntimeWorld, WorldServerCommand, WorldService};
use greybel_test_support::daemon::programs::TestProgramFolder;
use greybel_test_support::port::PortProbe;
use greybel_toolchain::ReleaseFeed;
use greyhack_setup::Platform;
use rmcp::ServiceExt as _;
use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};
use tokio::task::LocalSet;

/// Lists every toolset, as most tests call run and session tools.
pub fn create_options() -> ServerOptions {
    let programs = TestProgramFolder::instance();
    let launcher = programs.launcher();
    let worlds = programs
        .folder()
        .join(format!("worlds-{}", launcher.access().port));
    let world = WorldService::new(
        launcher.access().clone(),
        launcher.command().clone(),
        WorldServerCommand::new(Vec::<String>::new()).with_worlds(Some(worlds)),
        TestProgramFolder::IDLE_TIMEOUT,
    );

    let doctor_folder = programs
        .folder()
        .join(format!("doctor-{}", launcher.access().port));
    let doctor = DoctorOptions {
        toolchain_folder: doctor_folder.join("toolchains"),
        feed: ReleaseFeed::from_url(&format!("http://127.0.0.1:{}", PortProbe::find())),
        daemon_port: launcher.access().port,
        game: Some(doctor_folder.join("no-game")),
        hook_port: Some(HookPort {
            port: PortProbe::find(),
            origin: "the test's port".to_owned(),
        }),
        cache_folder: doctor_folder.join("cache"),
        ..DoctorOptions::new(Some("test-version"), Platform::MacOS)
    };

    ServerOptions {
        tools: ToolSelection::all(),
        allow_game: false,
        port: 7777,
        version: "test-version",
        runtime: RuntimeEnvironment {
            launcher,
            world: RuntimeWorld::Service(world),
        },
        doctor,
    }
}

pub struct Client {
    writer: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
    next_id: u64,
    pub server_info: Value,
    pub instructions: String,
    elicitation_results: VecDeque<Value>,
    pub elicitation_messages: Vec<String>,
}

impl Client {
    pub async fn connect(options: ServerOptions) -> Self {
        Self::connect_with_elicitation(options, Vec::new()).await
    }

    pub async fn connect_with_elicitation(options: ServerOptions, results: Vec<Value>) -> Self {
        let (client, server) = tokio::io::duplex(1 << 20);

        tokio::task::spawn_local(async move {
            let service = Server::new(options)
                .serve(tokio::io::split(server))
                .await
                .expect("the server starts");
            let _ = service.waiting().await;
        });

        let (reader, writer) = tokio::io::split(client);
        let mut client = Self {
            writer,
            lines: BufReader::new(reader).lines(),
            next_id: 1,
            server_info: Value::Null,
            instructions: String::new(),
            elicitation_results: results.into(),
            elicitation_messages: Vec::new(),
        };
        let capabilities = if client.elicitation_results.is_empty() {
            json!({})
        } else {
            json!({ "elicitation": { "form": {} } })
        };

        let initialization = client
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": capabilities,
                    "clientInfo": { "name": "test", "version": "0" }
                }),
            )
            .await;

        client.server_info = initialization["serverInfo"].clone();
        client.instructions = initialization["instructions"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        client
            .send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialization" }))
            .await;

        client
    }

    async fn send(&mut self, message: &Value) {
        let mut line = message.to_string();

        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("the server reads");
    }

    pub async fn request(&mut self, method: &str, params: Value) -> Value {
        self.exchange(method, params).await["result"].clone()
    }

    pub async fn exchange(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;

        self.next_id += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;

        loop {
            let line = self
                .lines
                .next_line()
                .await
                .expect("the server writes")
                .expect("a response");
            let message: Value = serde_json::from_str(&line).expect("JSON");

            if message["method"] == "elicitation/create" {
                self.elicitation_messages.push(
                    message["params"]["message"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );

                let result = self
                    .elicitation_results
                    .pop_front()
                    .unwrap_or_else(|| json!({ "action": "decline" }));

                self.send(&json!({ "jsonrpc": "2.0", "id": message["id"], "result": result }))
                    .await;
            } else if message["id"] == id {
                return message;
            }
        }
    }

    pub async fn call_for_result(&mut self, name: &str, arguments: Value) -> Value {
        self.request(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
        .await
    }

    pub async fn call(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let result = self.call_for_result(name, arguments).await;

        Self::extract_text(&result)
    }

    pub async fn call_with_progress(
        &mut self,
        name: &str,
        arguments: Value,
        token: u64,
    ) -> (String, bool) {
        let result = self
            .request(
                "tools/call",
                json!({ "name": name, "arguments": arguments, "_meta": { "progressToken": token } }),
            )
            .await;

        Self::extract_text(&result)
    }

    fn extract_text(result: &Value) -> (String, bool) {
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();

        (text, result["isError"] == true)
    }

    pub async fn list_tools(&mut self) -> Vec<Value> {
        let result = self.request("tools/list", json!({})).await;

        result["tools"].as_array().expect("tools").clone()
    }

    pub async fn list_tool_names(&mut self) -> Vec<String> {
        self.list_tools()
            .await
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name").to_owned())
            .collect()
    }
}

pub fn run<F: Future>(future: F) -> F::Output {
    let _current_directory = CurrentDirectory::share();

    block_on(future)
}

pub fn run_in_current_directory<F: Future>(folder: &Path, future: F) -> F::Output {
    let _current_directory = CurrentDirectory::enter(folder);

    block_on(future)
}

fn block_on<F: Future>(future: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio's runtime builds");

    LocalSet::new().block_on(&runtime, future)
}
