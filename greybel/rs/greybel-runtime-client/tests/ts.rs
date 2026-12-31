//! Set `UPDATE_TS=1` when running the tests to regenerate the files.

use std::path::PathBuf;
use std::time::Duration;

use greybel_daemon_client::{ClientToolchain, DaemonCommand};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{ServiceParameter, ServiceScope, ServiceUse};
use greybel_runtime_client::{WorldServerCommand, WorldService};
use greybel_test_support::definition::protocols::create_typescript;
use greybel_toolchain::{ReleaseFeed, ToolchainStore};

/// VS Code and the `greybel` commands share a seed's world server, so both must describe it identically.
#[test]
fn should_describe_the_world_services_of_the_typescript_package() {
    let create_service = |worlds: Option<&str>, idle_timeout: u64| {
        WorldService::new(
            DaemonAccess {
                port: 1,
                token_file: PathBuf::from("token"),
            },
            DaemonCommand::from_toolchain(
                ClientToolchain::new(
                    ToolchainStore::new(
                        PathBuf::from("/toolchains"),
                        ReleaseFeed::from_url("http://127.0.0.1:9"),
                        "greybel-runtime-client-test",
                    ),
                    "1.2.3",
                    None,
                ),
                Duration::ZERO,
            ),
            WorldServerCommand::new(Vec::<String>::new()).with_worlds(worlds.map(PathBuf::from)),
            Duration::from_secs(idle_timeout),
        )
    };
    let describe =
        |name: &str, seed: &str, worlds: Option<&str>, idle_timeout: u64, service: ServiceUse| {
            serde_json::json!({
                "name": name,
                "seed": seed,
                "worlds": worlds,
                "idleTimeout": idle_timeout,
                "key": {
                    "name": service.key.name,
                    "parameters": service.key.parameters.iter().map(|parameter| match parameter {
                        ServiceParameter::Text { value } => serde_json::json!({ "text": value }),
                        ServiceParameter::Folder { path } => serde_json::json!({ "folder": path }),
                        ServiceParameter::Port { port } => serde_json::json!({ "port": port }),
                    }).collect::<Vec<_>>(),
                },
                "program": u32::from(service.task.program),
                "toolchain": service.task.toolchain.map(|toolchain| toolchain.version),
                "arguments": service.task.arguments,
                "title": service.task.title,
                "endpointArgument": service.endpoint_argument,
                "scope": match service.scope {
                    ServiceScope::Shared => "shared",
                    ServiceScope::Task => "task",
                },
            })
        };
    let fixture = serde_json::json!([
        describe(
            "shared",
            "test",
            None,
            600,
            create_service(None, 600).create_service_use("test")
        ),
        describe(
            "worlds folder",
            "a \"quoted\" seed",
            Some("/tmp/worlds"),
            30,
            create_service(Some("/tmp/worlds"), 30).create_service_use("a \"quoted\" seed"),
        ),
        describe(
            "own world",
            "test",
            Some("/tmp/worlds"),
            600,
            create_service(Some("/tmp/worlds"), 600).create_private_service_use("test"),
        ),
    ]);

    create_typescript("greybel-runtime-client").assert_up_to_date(
        "test/world-services.json",
        format!(
            "{}\n",
            serde_json::to_string_pretty(&fixture).expect("JSON serializes")
        ),
    );
}
