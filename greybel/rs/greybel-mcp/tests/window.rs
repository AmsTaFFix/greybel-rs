use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greybel_mcp::ServerOptions;
use greybel_test_support::game::message_hook::MockMessageHook;
use greyhack_message_hook_client::Payload as _;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
use greyhack_message_hook_client::protocol::provider::{
    ContextCompletionRpc, ContextCreationRpc, GuiEventType, GuiOpsClientRpc,
    MessageHookNotification, StatusRpc,
};
use serde_json::{Value, json};
use typedef_core::Bytes;

use crate::support::{Client, create_options, run};

const LOGIN_CODE: &str = "w = create_window(\"Login\", 300, 200)
w.add_label(\"title\", \"Welcome <b>back</b>\")
w.add_input(\"user\", \"\")
w.add_input(\"pass\", \"\", 1)
w.add_button(\"ok\", \"OK\")
w.show
while true
\te = w.wait_event
\tif e == null or e.type == \"close\" then break
\tif e.type == \"click\" then print(\"login \" + e.values.user + \" \" + e.values.pass)
end while
print(\"done\")";

const LOGIN_EVENTS: &str = r#"[{"set": {"user": "bob", "pass": "secret"}}, {"click": "ok", "at_seconds": 0.1}, {"close": true, "at_seconds": 0.5}]"#;

fn create_login_events() -> Value {
    serde_json::from_str(LOGIN_EVENTS).expect("the events parse")
}

fn read_text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn read_images(result: &Value) -> Vec<greyhack_terminal_text::RgbaImage> {
    result["content"]
        .as_array()
        .expect("contents")
        .iter()
        .filter(|content| content["type"] == "image")
        .map(|content| {
            let png = STANDARD
                .decode(content["data"].as_str().expect("image data"))
                .expect("base64");

            greyhack_terminal_text::RgbaImage::decode_png(&png).expect("a PNG")
        })
        .collect()
}

async fn run_login(client: &mut Client, arguments: Value) -> (String, Value) {
    let mut request = json!({ "code": LOGIN_CODE });

    request
        .as_object_mut()
        .expect("an object")
        .extend(arguments.as_object().expect("an object").clone());

    let result = client.call_for_result("run", request).await;
    let text = read_text(&result);

    assert_ne!(result["isError"], true, "{text}");

    (text, result)
}

#[test]
fn should_log_in_through_the_window_counting_from_its_appearance() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, result) = run_login(
            &mut client,
            json!({ "window_events": create_login_events(), "window_events_from": "window" }),
        )
        .await;

        assert!(text.contains("\nlogin bob secret\ndone\n"), "{text}");
        assert!(
            text.contains("\n\nScript windows:\nwindow 1 \"Login\" 300×200 shown at "),
            "{text}"
        );
        assert!(text.contains(" by the player (program "), "{text}");

        let widgets = [
            "  label     title      \"Welcome <b>back</b>\"",
            "  input     user       value \"bob\"",
            "  password  pass       value \"secret\"",
            "  button    ok         \"OK\"",
            "page events:    ",
        ]
        .join("\n");

        assert!(text.contains(&widgets), "{text}");
        assert!(text.contains(" click ok → sent · "), "{text}");
        assert!(
            text.contains(" click ok values {\"user\": \"bob\", \"pass\": \"secret\"} · "),
            "{text}"
        );
        assert!(text.contains(" close values {"), "{text}");
        assert!(
            text.contains(" set pass, user → performed (window 1)\n  "),
            "{text}"
        );
        assert!(text.contains(" close → performed (window 1)"), "{text}");

        let images = read_images(&result);

        assert_eq!(images.len(), 1, "{text}");
        assert!(images[0].width >= 300 && images[0].height >= 200);
    });
}

#[test]
fn should_deliver_events_at_the_programs_reads() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, _) = run_login(
            &mut client,
            json!({ "window_events": [
                {"set": {"user": "ada", "pass": "pw"}, "at_wait": 1},
                {"click": "ok", "at_wait": 1},
                {"close": true, "at_wait": 2},
                {"click": "ok", "at_wait": 9}
            ] }),
        )
        .await;

        assert!(text.contains("\nlogin ada pw\ndone\n"), "{text}");
        assert!(
            text.contains(
                "\n  click ok → not performed: the program read its window events 2 times (at_wait 9)"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_start_the_window_clock_on_output_and_window_text() {
    let code = format!("print(\"loading\")\nwait(0.3)\nprint(\"Ready\")\n{LOGIN_CODE}");

    run(async {
        let mut client = Client::connect(create_options()).await;

        for clock in [
            json!("start"),
            json!("first_output"),
            json!({"output": "Ready"}),
            json!({"window_text": "Welcome back"}),
        ] {
            let result = client
                .call_for_result(
                    "run",
                    json!({
                        "code": code,
                        "window_events": [
                            {"set": {"user": "bob", "pass": "x"}, "at_seconds": 0.6},
                            {"click": "ok", "at_seconds": 0.7},
                            {"close": true, "at_seconds": 1.2}
                        ],
                        "window_events_from": clock,
                    }),
                )
                .await;
            let text = read_text(&result);

            assert!(text.contains("\nlogin bob x\ndone\n"), "{clock}: {text}");
        }
    });
}

#[test]
fn should_report_actions_a_player_couldnt_do_and_events_the_program_drops() {
    let code = "w = create_window(\"Form\")
w.add_label(\"title\", \"Hello\")
b = w.add_button(\"ok\", \"OK\")
off = w.add_button(\"off\", \"Off\")
off.set_enabled(0)
w.show
wait(0.5)
b.set_enabled(0)
e = w.poll_event
if e == null then print(\"event none\")
wait(0.3)
w.close";

    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": code,
                    "window_events": [
                        {"click": "ok", "at_seconds": 0.1},
                        {"click": "title", "at_seconds": 0.15},
                        {"click": "off", "at_seconds": 0.2},
                        {"change": "nothing", "at_seconds": 0.25},
                        {"close": true, "window": 2, "at_seconds": 0.3}
                    ],
                    "window_events_from": "window",
                }),
            )
            .await;
        let text = read_text(&result);

        assert!(text.contains("\nevent none\n"), "{text}");
        assert!(
            text.contains(" click ok → dropped: the widget was disabled"),
            "{text}"
        );
        assert!(
            text.contains(
                " click title → refused: widget title (label) can't be clicked (window 1)"
            ),
            "{text}"
        );
        assert!(
            text.contains(" click off → refused: widget off is disabled (window 1)"),
            "{text}"
        );
        assert!(
            text.contains(" change nothing → refused: the window has no widget nothing (window 1)"),
            "{text}"
        );
        assert!(
            text.contains(
                "\n  close → not performed: window 2 was never shown (window_events_from: window)"
            ),
            "{text}"
        );
        assert!(text.contains(" by the program (program "), "{text}");
    });
}

#[test]
fn should_refuse_invalid_window_events() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(1)",
                    "window_events": [{"click": "ok", "close": true}],
                }),
            )
            .await;

        assert!(is_error);
        assert_eq!(
            text,
            "In `window_events`, window event 1 needs exactly one of `set`, `click`, `change`, `submit` and `close`."
        );
    });
}

#[test]
fn should_draw_the_window_beside_each_frame() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, result) = run_login(
            &mut client,
            json!({
                "window_events": create_login_events(),
                "window_events_from": "window",
                "frames": {"count": 2, "windows": true},
            }),
        )
        .await;

        assert!(
            text.contains(
                "\nEach frame shows the script window to its right, drawn by Greybel's window core."
            ),
            "{text}"
        );

        assert_eq!(read_images(&result).len(), 2, "{text}");
    });
}

#[test]
fn should_check_the_window_and_the_events_in_test_cases() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-window-{}", std::process::id()));
    let screenshot = folder.join("window.png");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": LOGIN_CODE,
                    "cases": [
                        {
                            "name": "login",
                            "window_events": create_login_events(),
                            "window_events_from": "window",
                            "contains": ["login bob secret"],
                            "expected_window": {
                                "title": "Login",
                                "contains": ["Welcome back", "OK"],
                                "values": {"user": "bob"},
                                "closed": true
                            },
                            "expected_events": [{"type": "click", "id": "ok"}, {"type": "close"}],
                            "window_screenshot_path": screenshot.display().to_string()
                        },
                        {
                            "name": "wrong",
                            "window_events": create_login_events(),
                            "window_events_from": "window",
                            "expected_window": {
                                "title": "Sign in",
                                "contains": ["Goodbye"],
                                "values": {"user": "eve", "title": "x", "missing": "1"},
                                "closed": false
                            },
                            "expected_events": [{"type": "submit", "id": "user"}]
                        }
                    ]
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("1 of 2 cases passed.\n"), "{text}");
        assert!(
            text.contains("\nPASS 1 \"login\"\n  Saved the window screenshot to "),
            "{text}"
        );
        assert!(
            text.contains(
                "\nFAIL 2 \"wrong\"\n  The window's title is \"Login\", not \"Sign in\".\n  The window doesn't show \
                 \"Goodbye\".\n  The window has no widget missing.\n  Widget title (label) has no value.\n  Widget \
                 user has the value \"bob\", not \"eve\".\n  The window was closed.\n  The program took the window \
                 events click ok, close, not submit user.\n  Script windows:\n  window 1 \"Login\""
            ),
            "{text}"
        );
    });

    let png = std::fs::read(&screenshot).expect("the window screenshot");

    assert!(greyhack_terminal_text::RgbaImage::decode_png(&png).is_ok());

    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn should_compare_the_last_window_with_a_picture_and_save_the_comparison() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-window-compare-{}", std::process::id()));
    let screenshot = folder.join("window.png");
    let comparison = folder.join("comparison.png");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let login = json!({
            "window_events": create_login_events(),
            "window_events_from": "window",
        });
        let mut first = login.clone();
        let mut second = login;

        first["window_screenshot_path"] = screenshot.display().to_string().into();
        second["compare_window_image"] = screenshot.display().to_string().into();
        second["compare_window_path"] = comparison.display().to_string().into();

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({ "code": LOGIN_CODE, "cases": [first, second] }),
            )
            .await;
        let (windowless, _) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(1)",
                    "cases": [{ "compare_window_image": screenshot.display().to_string() }]
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("2 of 2 cases passed.\n"), "{text}");
        assert!(
            text.contains(&format!(
                "on the left, the screenshot on the right, both {} px high. Mean difference 0.0% at the \
                 screenshot's size.\n  Saved the comparison image to {}.",
                greyhack_terminal_text::RgbaImage::decode_png(
                    &std::fs::read(&screenshot).expect("the window screenshot")
                )
                .expect("a PNG")
                .height,
                comparison.display()
            )),
            "{text}"
        );
        assert!(
            windowless.contains("\n  The program showed no script window to save or compare."),
            "{windowless}"
        );
    });

    let png = std::fs::read(&comparison).expect("the comparison image");

    assert!(greyhack_terminal_text::RgbaImage::decode_png(&png).is_ok());

    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn should_act_in_a_sessions_window_and_show_it() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "session_start",
                json!({ "code": LOGIN_CODE, "wait_seconds": 0.5 }),
            )
            .await;

        assert!(!is_error, "{text}");

        let (text, is_error) = client
            .call(
                "session_window_event",
                json!({ "session": 1, "event": {"set": {"user": "kim", "pass": "pw"}}, "wait_seconds": 0.1 }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("Window event: set pass, user → performed."),
            "{text}"
        );

        let (text, _) = client
            .call(
                "session_window_event",
                json!({ "session": 1, "event": {"click": "nothing"}, "wait_seconds": 0.1 }),
            )
            .await;

        assert!(
            text.contains(
                "Window event: click nothing → refused: the window has no widget nothing."
            ),
            "{text}"
        );

        let (text, _) = client
            .call(
                "session_window_event",
                json!({ "session": 1, "event": {"click": "ok"}, "wait_seconds": 0.5 }),
            )
            .await;

        assert!(text.contains("login kim pw"), "{text}");

        let result = client
            .call_for_result("session_window", json!({ "session": 1 }))
            .await;
        let text = read_text(&result);

        assert!(
            text.starts_with("Session 1:\nScript windows:\nwindow 1 \"Login\""),
            "{text}"
        );
        assert!(
            text.contains(" click ok values {\"user\": \"kim\", \"pass\": \"pw\"}"),
            "{text}"
        );
        assert_eq!(read_images(&result).len(), 1, "{text}");

        let (text, is_error) = client
            .call(
                "session_window_event",
                json!({ "session": 1, "event": {"close": true, "at_seconds": 1} }),
            )
            .await;

        assert!(is_error);
        assert!(
            text.starts_with("A session's window event happens now"),
            "{text}"
        );

        client.call("session_end", json!({ "session": 1 })).await;
    });
}

/// `JsonConvert.SerializeObject` output for a shown input and button.
const GAME_OPS: &str = r##"[{"op":0,"window":1,"id":null,"widget":0,"parent":null,"text":"Login","value":null,"items":null,"width":300,"height":200,"rows":0,"enabled":null,"visible":null,"color":null,"program":"login"},{"op":1,"window":1,"id":"user","widget":2,"parent":null,"text":null,"value":"","items":null,"width":0,"height":0,"rows":0,"enabled":null,"visible":null,"color":null,"program":null},{"op":1,"window":1,"id":"ok","widget":1,"parent":null,"text":"OK","value":null,"items":null,"width":0,"height":0,"rows":0,"enabled":null,"visible":null,"color":null,"program":null},{"op":3,"window":1,"id":null,"widget":0,"parent":null,"text":null,"value":null,"items":null,"width":0,"height":0,"rows":0,"enabled":null,"visible":null,"color":null,"program":null}]"##;

fn start_window_hook() -> MockMessageHook {
    let context_id = Arc::new(Mutex::new(String::new()));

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
            MessageHookNotification::CreateContextRpc(create) => {
                *context_id.lock().expect("the context id") = create.context_id.to_string();

                vec![
                    MockMessageHook::create_reply(ContextCreationRpc {
                        context_id: create.context_id.clone(),
                        terminal_pid: 42,
                        streaming_modes: None,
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
                    context_id: context_id.lock().expect("the context id").clone().into(),
                    is_failed: false,
                    covered_microseconds: None,
                })]
            }
            _ => Vec::new(),
        }),
        None,
    )
}

#[test]
fn should_send_an_in_game_windows_events_to_the_game() {
    run(async {
        let mut hook = start_window_hook();
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "window_events": [
                        {"set": {"user": "ann"}},
                        {"click": "ok", "at_seconds": 0.05},
                        {"close": true, "at_seconds": 0.4}
                    ],
                    "window_events_from": "window",
                }),
            )
            .await;
        let text = read_text(&result);

        assert_ne!(result["isError"], true, "{text}");
        assert!(
            text.contains("\nScript windows:\nwindow 1 \"Login\" 300×200 shown at "),
            "{text}"
        );
        assert!(
            text.contains(
                "\nprogram events: taken by Grey Hack's GuiState, which doesn't report them\n"
            ),
            "{text}"
        );
        assert_eq!(read_images(&result).len(), 1, "{text}");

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
                    "ok".to_owned(),
                    GuiEventType::Click,
                    BTreeMap::from([("user".to_owned(), "ann".to_owned())]),
                ),
                (
                    42,
                    1,
                    String::new(),
                    GuiEventType::Close,
                    BTreeMap::from([("user".to_owned(), "ann".to_owned())]),
                ),
            ]
        );
    });
}

#[test]
fn should_refuse_read_counts_in_game() {
    run(async {
        let hook = start_window_hook();
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "window_events": [{"click": "ok", "at_wait": 1}],
                }),
            )
            .await;

        assert!(is_error);
        assert!(
            text.starts_with("`at_wait` counts the program's reads of its window events"),
            "{text}"
        );

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "cases": [{"expected_events": [{"type": "close"}]}],
                }),
            )
            .await;

        assert!(is_error);
        assert!(
            text.starts_with("`expected_events` lists the events the program took"),
            "{text}"
        );
    });
}
