use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use greybel_deploy::{Command, DeployLine, Response};
use greybel_test_support::game::message_hook::{MockMessageHook, Reply};
use greyhack_message_hook_client::Payload as _;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
use greyhack_message_hook_client::protocol::provider::{
    DeployCompletionRpc, DeployPromptRpc, MessageHookNotification, StatusRpc,
};
use serde_json::json;
use typedef_core::Bytes;

use super::Client;
use super::code::{create_project_from_files, format_path};

pub struct ImportProject;

impl ImportProject {
    pub const OUTPUT: &str = "total 14520";

    pub fn create(name: &str, ingame_directory: &str, is_split: bool) -> PathBuf {
        let mut main = String::from("import_code(\"lib.src\")\ntotal = 0\n");

        for value in 1..=120 {
            let _ = writeln!(main, "total = total + {value}");
        }

        main.push_str("print(\"total \" + double(total))\n");

        create_project_from_files(
            name,
            &[
                (
                    "greybel.json",
                    &format!(
                        r#"{{ "build": {{ "ingameDirectory": "{ingame_directory}", "split": {{ "active": {is_split}, "maxChars": 1000 }} }} }}"#
                    ),
                ),
                ("main.src", &main),
                (
                    "lib.src",
                    "double = function(value)\n\treturn value * 2\nend function\n",
                ),
            ],
        )
    }

    pub async fn build_and_import(client: &mut Client, folder: &Path) -> (String, String) {
        let (build, is_build_error) = client
            .call(
                "build",
                json!({
                    "path": format_path(folder, "main.src"),
                    "output": format_path(folder, "build"),
                }),
            )
            .await;

        assert!(!is_build_error, "{build}");

        let (import, is_import_error) = client
            .call(
                "import_into_game",
                json!({ "path": format_path(folder, "build") }),
            )
            .await;

        assert!(!is_import_error, "{import}");

        (build, import)
    }

    pub fn read_ingame_folder(build: &str) -> &str {
        build
            .split("In-game folder: ")
            .nth(1)
            .and_then(|text| text.split(' ').next())
            .expect("the build names its in-game folder")
    }
}

pub struct DeployHook {
    pub hook: MockMessageHook,
    writes: Arc<Mutex<Vec<(String, String)>>>,
}

impl DeployHook {
    pub fn start() -> Self {
        let writes = Arc::new(Mutex::new(Vec::new()));
        let hook = MockMessageHook::start(
            Arc::new({
                let writes = Arc::clone(&writes);

                move |request| Self::respond(request, &writes)
            }),
            None,
        );

        Self { hook, writes }
    }

    pub fn writes(&self) -> Vec<(String, String)> {
        self.writes.lock().expect("unlocked").clone()
    }

    pub fn create_install_code(&self, entry: &str, folder: &str) -> String {
        let writes = self.writes();
        let entry = writes
            .iter()
            .map(|(path, _)| path)
            .find(|path| path.ends_with(entry))
            .unwrap_or_else(|| panic!("the import writes {entry}: {writes:?}"));
        let mut code = String::from(
            "computer = get_shell.host_computer\nwrite = function(path, text)\n\tparts = path.split(\"/\")\n\tfolder \
             = \"\"\n\tfor name in parts[1:-1]\n\t\tparent = folder\n\t\tif parent == \"\" then parent = \"/\"\n\t\tif \
             computer.File(folder + \"/\" + name) == null then computer.create_folder(parent, name)\n\t\tfolder = \
             folder + \"/\" + name\n\tend for\n\tcomputer.touch(folder, parts[-1])\n\tcomputer.File(path).set_content(text)\nend \
             function\n",
        );

        for (path, content) in &writes {
            let lines: Vec<String> = content
                .split('\n')
                .map(|line| {
                    format!(
                        "\"{}\"",
                        line.replace('"', "\"\"")
                            .replace("import_code", "import_\"+\"code")
                    )
                })
                .collect();
            let _ = writeln!(
                code,
                "write(\"{path}\", [{}].join(char(10)))",
                lines.join(", ")
            );
        }

        let _ = write!(
            code,
            "print(\"build: \" + get_shell.build(\"{entry}\", \"{folder}\", 0))\nget_shell.launch(\"{folder}/main\")"
        );

        code
    }

    fn respond(
        request: &MessageHookNotification,
        writes: &Mutex<Vec<(String, String)>>,
    ) -> Vec<Reply> {
        match request {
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
                vec![Self::create_prompt(&session.session_id, &[])]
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
                        Command::Write { path, content, .. } => {
                            writes
                                .lock()
                                .expect("unlocked")
                                .push((path.clone(), content.clone()));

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

                vec![Self::create_prompt(&input.session_id, &responses)]
            }
            _ => Vec::new(),
        }
    }

    fn create_prompt(session_id: &str, responses: &[Response]) -> Reply {
        MockMessageHook::create_reply(DeployPromptRpc {
            session_id: session_id.to_owned().into(),
            line: Bytes::from_text(&DeployLine::encode(responses)),
        })
    }
}
