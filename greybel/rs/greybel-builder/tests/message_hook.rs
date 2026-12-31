use std::sync::{Arc, Mutex};

use duplex_transport::Error;
use greybel_bundler::AssetBundle;
use greybel_deploy::{Command, DeployLine, Response};
use greybel_documents::Uri;
use greybel_test_support::game::message_hook::{MockMessageHook, Reply};
use greybel_test_support::local::run_local;
use greyhack_message_hook_client::Payload;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
use greyhack_message_hook_client::protocol::provider::{
    DeployCompletionRpc, DeployPromptRpc, MessageHookNotification, StatusRpc,
};
use typedef_core::Bytes;

use crate::support::editor::{AssetSettings, Build, BuildFailure, Import};
use crate::support::requests::build;
use crate::support::{Harness, MAIN};

fn start_deploy_hook(writes: Arc<Mutex<Vec<String>>>) -> MockMessageHook {
    MockMessageHook::start(
        Arc::new(move |request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: PLUGIN_VERSION.into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::DeploySessionRpc(session) => {
                vec![create_prompt(&session.session_id, &[])]
            }
            MessageHookNotification::DeployInputRpc(input) => {
                let line = input.input.decode_text();

                if line.is_empty() {
                    return vec![MockMessageHook::create_reply(DeployCompletionRpc {
                        session_id: input.session_id.clone().into_owned().into(),
                        error_message: "".into(),
                        output: Bytes::default(),
                    })];
                }

                let commands = DeployLine::read::<Command>(&line).expect("a command batch");
                let responses: Vec<Response> = commands
                    .iter()
                    .map(|command| match command {
                        Command::Check { files, .. } => Response::Check {
                            changes: (0..u32::try_from(files.len()).expect("few files")).collect(),
                            deletions: Vec::new(),
                        },
                        Command::Write { path, .. } => {
                            writes.lock().expect("unlocked").push(path.clone());

                            Response::Write
                        }
                        Command::Compile { entry, .. } => Response::Compile {
                            path: entry.clone(),
                        },
                        Command::Cleanup => Response::Cleanup,
                        Command::Finish { .. } => Response::Finish,
                        Command::Plan { .. } => Response::Plan,
                    })
                    .collect();

                vec![create_prompt(&input.session_id, &responses)]
            }
            _ => Vec::new(),
        }),
        None,
    )
}

fn create_prompt(session_id: &str, responses: &[Response]) -> Reply {
    MockMessageHook::create_reply(DeployPromptRpc {
        session_id: session_id.to_owned().into(),
        line: Bytes::from_text(&DeployLine::encode(responses)),
    })
}

#[test]
fn should_deploy_the_bundle_parts_instead_of_the_bundled_assets() {
    let writes = Arc::new(Mutex::new(Vec::new()));
    let hook = start_deploy_hook(Arc::clone(&writes));
    let mut harness = Harness::new(&[
        (
            MAIN,
            "#import assets from \"bundle.src\"\nprint(assets.read(\"maps/a.txt\"))",
        ),
        ("file:///project/maps/a.txt", "#..#"),
        ("file:///project/maps/b.txt", "#.#"),
    ]);
    let message = Build {
        root: Some("file:///project".into()),
        assets: Some(AssetSettings {
            files: vec!["maps/*.txt".to_owned()],
            exclude: Vec::new(),
            ingame_folder: "/root/project/assets".to_owned(),
            bundle_module: Some("bundle.src".into()),
        }),
        ..build(&[MAIN], None, Some(hook.port))
    };
    let part = AssetBundle {
        ingame_folder: "/root/project/assets".to_owned(),
        project_key: AssetBundle::create_project_key(
            &Uri::parse("file:///project").expect("a folder URI"),
        ),
        files: Vec::new(),
    }
    .part_name(1);

    let result = run_local(async { harness.request_on_io(&message).await }).expect("deployed");

    assert_eq!(
        *writes.lock().expect("unlocked"),
        [
            format!("/root/project/assets/{part}"),
            "/root/project/main.src".to_owned()
        ]
    );
    assert_eq!(result.deploy.map(|report| report.write_count), Some(2));
}

#[test]
fn should_import_a_build_folder_where_the_build_placed_its_files() {
    let writes = Arc::new(Mutex::new(Vec::new()));
    let hook = start_deploy_hook(Arc::clone(&writes));
    let index = r#"{"ingameDirectory":"/root/abcde","buildDirectory":"/root","files":{"main.src":{},"main.1.src":{}}}"#;
    let files = [
        ("file:///project/build/.greybel-source-maps.json", index),
        (
            "file:///project/build/main.src",
            "import_code(\"/root/abcde/main.1.src\")",
        ),
        ("file:///project/build/main.1.src", "print(1)"),
        ("file:///project/build/installer0.src", "print(2)"),
        ("file:///project/notes.txt", "notes"),
    ];
    let mut harness = Harness::new(&files);
    let import = Import {
        root: "file:///project".into(),
        files: files
            .iter()
            .map(|(path, _)| (*path).to_owned())
            .collect::<Vec<_>>()
            .into(),
        ingame_directory: "/home/user/".into(),
        port: hook.port,
    };

    let import_result = run_local(async { harness.request_on_io(&import).await });

    assert_eq!(import_result, Ok(4));
    assert_eq!(
        *writes.lock().expect("unlocked"),
        [
            "/root/abcde/main.src",
            "/root/abcde/main.1.src",
            "/root/installer0.src",
            "/home/user/notes.txt"
        ]
    );
}

#[test]
fn should_report_a_message_hook_of_another_version_while_importing() {
    let hook = MockMessageHook::with_status("1.2.3", true, Some(2));
    let mut harness = Harness::new(&[(MAIN, "print(1)")]);
    let import = Import {
        root: "file:///project".into(),
        files: vec![MAIN.to_owned()].into(),
        ingame_directory: "/root/import".into(),
        port: hook.port,
    };

    let import_result = run_local(async { harness.request_on_io(&import).await });

    assert!(
        matches!(
            &import_result,
            Err(Error::Failure(BuildFailure::Unreachable { .. }))
        ),
        "{import_result:?}"
    );

    let hook_versions = harness.hook_versions.borrow();

    assert_eq!(hook_versions.len(), 1, "{hook_versions:?}");
    assert_eq!(hook_versions[0].0, "1.2.3");
    assert_ne!(hook_versions[0].1, "1.2.3");
}
