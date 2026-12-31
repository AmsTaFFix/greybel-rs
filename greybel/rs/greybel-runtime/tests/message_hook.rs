use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use duplex_core::ErrorCode;
use greybel_io::{
    CensorMode, Echo, GuiEventKind, GuiHost, GuiOp, GuiWidget, InputFuture, Key, KeyPoll, Stdin,
};
use greybel_runtime::Runtime;
use greybel_runtime::protocol::{Environment, Exit, Launch, LaunchFailure};
use greybel_test_support::game::message_hook::MockMessageHook;
use greyhack_message_hook_client::Payload;
use greyhack_message_hook_client::protocol::provider::{
    ContextCompletionRpc, ContextCreationRpc, CreateContextRpc, GuiEventType, GuiOpsClientRpc,
    MessageHookNotification, RequestRefusalRpc, StatusRpc, TerminalKeyCaptureRpc,
};
use typedef_core::Bytes;

use crate::support::host::{create_setup, launch, run};
use crate::support::script_page::{PageTrigger, ScriptPage};

/// `JsonConvert.SerializeObject` output for a shown input and button.
const GAME_OPS: &str = r##"[{"op":0,"window":1,"id":null,"widget":0,"parent":null,"text":"Login","value":null,"items":null,"width":300,"height":200,"rows":0,"enabled":null,"visible":null,"color":null,"program":"myprogram"},{"op":1,"window":1,"id":"user","widget":2,"parent":null,"text":null,"value":"bob","items":null,"width":0,"height":0,"rows":0,"enabled":false,"visible":null,"color":null,"program":null},{"op":1,"window":1,"id":"pick","widget":6,"parent":null,"text":null,"value":"-1","items":["a","b"],"width":0,"height":0,"rows":3,"enabled":null,"visible":null,"color":"#FF0000","program":null},{"op":3,"window":1,"id":null,"widget":0,"parent":null,"text":null,"value":null,"items":null,"width":0,"height":0,"rows":0,"enabled":null,"visible":null,"color":null,"program":null}]"##;

#[test]
fn should_report_a_message_hook_of_another_version_and_continue() {
    let setup = create_setup("print(1)", Vec::new());
    let hook = MockMessageHook::with_status("1.2.3", false, None);

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            })
            .await;

        assert!(
            matches!(&exit, Err(LaunchFailure::Invalid { message, .. }) if message.contains("needs a single-player game")),
            "{exit:?}"
        );

        let hook_versions = setup.hook_versions.borrow();

        assert_eq!(hook_versions.len(), 1, "{hook_versions:?}");
        assert_eq!(hook_versions[0].0, "1.2.3");
        assert_ne!(hook_versions[0].1, "1.2.3");
    });
}

#[test]
fn should_run_without_a_profile_when_the_hook_has_no_profile_capability() {
    let setup = create_setup("print(1)", Vec::new());
    let mut hook = MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: "1.2.3".into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(create) => vec![
                MockMessageHook::create_reply(ContextCreationRpc {
                    context_id: create.context_id.clone(),
                    terminal_pid: 42,
                    streaming_modes: None,
                }),
                MockMessageHook::create_reply(ContextCompletionRpc {
                    context_id: create.context_id.clone(),
                    is_failed: false,
                    covered_microseconds: None,
                }),
            ],
            _ => Vec::new(),
        }),
        None,
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                profile: Some(crate::support::editor::PROFILE_FUNCTIONS),
                ..launch(false, &[])
            })
            .await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert!(
            setup
                .logs
                .borrow()
                .iter()
                .any(|message| message.contains("profiling needs message hook"))
        );

        while let Ok(message) = hook.messages.try_recv() {
            if let MessageHookNotification::CreateContextRpc(create) = message {
                assert!(!create.profile);
            }
        }
    });
}

#[test]
fn should_report_request_refusal_reason() {
    let setup = create_setup("print(1)", Vec::new());
    let hook = MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: "1.2.3".into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(create) => {
                vec![MockMessageHook::create_reply(RequestRefusalRpc {
                    request: i32::try_from(<CreateContextRpc as duplex_core::Message>::ID)
                        .expect("a message id"),
                    key: create.context_id.clone(),
                    reason: "This needs a single-player game.".into(),
                })]
            }
            _ => Vec::new(),
        }),
        None,
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            })
            .await;

        assert!(
            matches!(&exit, Err(LaunchFailure::Unreachable { message }) if message.ends_with("This needs a single-player game.")),
            "{exit:?}"
        );
    });
}

#[test]
fn should_name_why_the_connection_to_the_hook_ended_during_a_run() {
    let setup = create_setup("print(1)", Vec::new());
    let hook = MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: "1.2.3".into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(create) => vec![
                MockMessageHook::create_reply(ContextCreationRpc {
                    context_id: create.context_id.clone(),
                    terminal_pid: 42,
                    streaming_modes: None,
                }),
                // After the runtime handles the creation, which a close in the same turn would discard.
                Box::new(|channel| {
                    let channel = channel.clone();

                    tokio::task::spawn_local(async move {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        channel.close(ErrorCode::Timeout);
                    });
                }),
            ],
            _ => Vec::new(),
        }),
        None,
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            })
            .await;

        assert!(
            matches!(&exit, Ok(Exit::Crash { message, .. }) if message == "The connection to Grey Hack's message hook ended: the connection timed out."),
            "{exit:?}"
        );
    });
}

struct WindowHook;

impl WindowHook {
    fn start() -> MockMessageHook {
        Self::with_streaming_modes(None)
    }

    fn with_streaming_modes(modes: Option<&'static [&'static str]>) -> MockMessageHook {
        let context_id = Arc::new(Mutex::new(String::new()));

        MockMessageHook::start(
            Arc::new(move |request| match request {
                MessageHookNotification::HealthCheckRpc(_) => {
                    vec![MockMessageHook::create_reply(StatusRpc {
                        status: true,
                        has_player_client: true,
                        is_single_player: true,
                        plugin_version: "1.2.3".into(),
                        game_version: "0.9".into(),
                    })]
                }
                MessageHookNotification::CreateContextRpc(create) => {
                    *context_id.lock().unwrap() = create.context_id.to_string();

                    vec![
                        MockMessageHook::create_reply(ContextCreationRpc {
                            context_id: create.context_id.clone(),
                            terminal_pid: 42,
                            streaming_modes: modes.map(|modes| {
                                modes
                                    .iter()
                                    .map(|mode| (*mode).to_owned())
                                    .collect::<Vec<_>>()
                                    .into()
                            }),
                        }),
                        MockMessageHook::create_reply(GuiOpsClientRpc {
                            zip_ops: Bytes::from_text(GAME_OPS),
                            window_pid: 42,
                        }),
                    ]
                }
                MessageHookNotification::GuiEventServerRpc(event)
                    if event.event_type == GuiEventType::Close =>
                {
                    vec![MockMessageHook::create_reply(ContextCompletionRpc {
                        context_id: context_id.lock().unwrap().clone().into(),
                        is_failed: false,
                        covered_microseconds: None,
                    })]
                }
                _ => Vec::new(),
            }),
            None,
        )
    }

    fn create_page_ops() -> Vec<GuiOp> {
        vec![
            GuiOp::CreateWindow {
                window: 1,
                title: "Login".to_owned(),
                program: "myprogram".to_owned(),
                width: 300,
                height: 200,
            },
            GuiOp::AddWidget {
                window: 1,
                id: "user".to_owned(),
                widget: GuiWidget::Input,
                parent: None,
                text: None,
                value: Some("bob".to_owned()),
                items: None,
                rows: None,
                enabled: Some(false),
                visible: None,
                color: None,
            },
            GuiOp::AddWidget {
                window: 1,
                id: "pick".to_owned(),
                widget: GuiWidget::List,
                parent: None,
                text: None,
                value: Some("-1".to_owned()),
                items: Some(vec!["a".to_owned(), "b".to_owned()]),
                rows: Some(3),
                enabled: None,
                visible: None,
                color: Some("#FF0000".to_owned()),
            },
            GuiOp::ShowWindow { window: 1 },
        ]
    }
}

#[test]
fn should_forward_the_games_window_ops_to_the_page_and_the_pages_events_to_the_game() {
    let mut setup = create_setup("print(1)", Vec::new());
    let page = Rc::new(ScriptPage::default());

    page.send_on(
        PageTrigger::Show,
        GuiEventKind::Submit,
        Some("user"),
        &[("user", "alice")],
    );
    page.send_on(PageTrigger::Show, GuiEventKind::Close, None, &[]);
    setup.host.gui = Some(Rc::clone(&page) as Rc<dyn GuiHost>);

    let mut hook = WindowHook::start();

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = tokio::time::timeout(
            Duration::from_secs(10),
            controller.launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            }),
        )
        .await;

        assert_eq!(exit, Ok(Ok(Exit::Completion)));

        let mut events = Vec::new();

        while let Ok(message) = hook.messages.try_recv() {
            if let MessageHookNotification::GuiEventServerRpc(event) = message {
                events.push((
                    event.terminal_pid,
                    event.window_id,
                    event.widget_id.to_string(),
                    event.event_type,
                    event.values,
                ));
            }
        }

        assert_eq!(
            events,
            vec![
                (
                    42,
                    1,
                    "user".to_owned(),
                    GuiEventType::Submit,
                    BTreeMap::from([("user".to_owned(), "alice".to_owned())]),
                ),
                (42, 1, String::new(), GuiEventType::Close, BTreeMap::new()),
            ]
        );
    });

    assert_eq!(page.ops(), WindowHook::create_page_ops());
}

#[test]
fn should_censor_the_games_windows_by_the_players_streaming_modes() {
    let cases: [(Option<&'static [&'static str]>, Vec<CensorMode>); 3] = [
        (
            Some(&["IP", "BANK"]),
            vec![CensorMode::Ip, CensorMode::Bank],
        ),
        (
            Some(&["URL", "EMAIL", "NEW"]),
            vec![CensorMode::Url, CensorMode::Email],
        ),
        (None, Vec::new()),
    ];

    for (modes, censor) in cases {
        let mut setup = create_setup("print(1)", Vec::new());
        let page = Rc::new(ScriptPage::default());

        page.send_on(PageTrigger::Show, GuiEventKind::Close, None, &[]);
        setup.host.gui = Some(Rc::clone(&page) as Rc<dyn GuiHost>);

        let hook = WindowHook::with_streaming_modes(modes);

        run(async move {
            let (runtime, controller) = Runtime::with_host(setup.host);

            tokio::task::spawn_local(runtime.serve());

            let exit = tokio::time::timeout(
                Duration::from_secs(10),
                controller.launch(Launch {
                    environment: Environment::Game { port: hook.port },
                    ..launch(false, &[])
                }),
            )
            .await;

            assert_eq!(exit, Ok(Ok(Exit::Completion)));
        });

        assert_eq!(page.censors(), [censor], "{modes:?}");
    }
}

struct TapStdin;

impl Stdin for TapStdin {
    fn read_line(&self, _prompt: &str, _echo: Echo) -> InputFuture<String> {
        Box::pin(std::future::pending())
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        Box::pin(std::future::pending())
    }

    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        let d = Key::Char('d');

        Box::pin(async move {
            Ok(KeyPoll {
                key: Some(d),
                presses: vec![d],
                active_keys: vec![d, Key::Left],
                repeat_keys: Some(vec![Key::Left]),
                release_delays: vec![(d, Duration::from_millis(300))],
            })
        })
    }
}

#[test]
fn should_send_the_release_delays_of_a_terminal_without_key_ups_to_the_hook() {
    let mut setup = create_setup("print(1)", Vec::new());
    let release_delays = Arc::new(Mutex::new(Vec::new()));
    let hook_release_delays = Arc::clone(&release_delays);

    setup.host.stdin = Some(Rc::new(TapStdin));

    let hook = MockMessageHook::start(
        Arc::new(move |request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: "1.2.3".into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(create) => {
                vec![MockMessageHook::create_reply(ContextCreationRpc {
                    context_id: create.context_id.clone(),
                    terminal_pid: 42,
                    streaming_modes: None,
                })]
            }
            MessageHookNotification::TerminalKeysRpc(keys) if keys.has_key_state => {
                hook_release_delays
                    .lock()
                    .expect("the release delays")
                    .push(keys.release_delays.clone());

                vec![MockMessageHook::create_reply(ContextCompletionRpc {
                    context_id: keys.context_id.to_string().into(),
                    is_failed: false,
                    covered_microseconds: None,
                })]
            }
            MessageHookNotification::TerminalKeysRpc(keys) => {
                vec![MockMessageHook::create_reply(TerminalKeyCaptureRpc {
                    context_id: keys.context_id.to_string().into(),
                    has_key_capture: true,
                })]
            }
            _ => Vec::new(),
        }),
        None,
    );

    run(async move {
        let (runtime, controller) = Runtime::with_host(setup.host);

        tokio::task::spawn_local(runtime.serve());

        let exit = controller
            .launch(Launch {
                environment: Environment::Game { port: hook.port },
                ..launch(false, &[])
            })
            .await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(
            release_delays.lock().expect("the release delays").first(),
            Some(&Some(BTreeMap::from([("d".to_owned(), 300)])))
        );
    });
}
