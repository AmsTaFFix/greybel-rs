pub fn read_complete_png(path: &std::path::Path) -> Vec<u8> {
    let png = std::fs::read(path).expect("saved PNG");

    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG signature");
    assert!(png.ends_with(b"\0\0\0\0IEND\xAE\x42\x60\x82"), "PNG IEND");
    greyhack_terminal_text::RgbaImage::decode_png(&png).expect("complete PNG");

    png
}

pub fn create_transaction_key_code() -> String {
    "#import greybel from \"greybel:util\"
#import scene from \"greybel:scene\"
greybel.init
print(\"ready\")
transaction = greybel.Transaction.create
transaction.begin
scene.palette([\"ff0000\"])
greybel.flush
wait(0.5)
result = transaction.commit
print(\"applied \" + result.is_applied)
polled = []
for i in range(1, 40)
\tkey = poll_input
\tif key != \"\" and polled.indexOf(key) == null then polled.push(key)
\twait(0.05)
end for
print(\"polled \" + polled.join(\",\"))"
        .to_owned()
}

pub fn start_single_player_hook() -> greybel_test_support::game::message_hook::MockMessageHook {
    use std::sync::Arc;

    use greybel_test_support::game::message_hook::MockMessageHook;
    use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
    use greyhack_message_hook_client::protocol::provider::{MessageHookNotification, StatusRpc};

    MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: PLUGIN_VERSION.into(),
                    game_version: "0.9".into(),
                })]
            }
            _ => Vec::new(),
        }),
        None,
    )
}

pub fn start_game_hook_with_updates(
    create_updates: fn(&str) -> Vec<greybel_test_support::game::message_hook::Reply>,
) -> greybel_test_support::game::message_hook::MockMessageHook {
    start_game_hook_with_paced_updates(std::time::Duration::from_millis(30), create_updates)
}

pub fn start_game_hook_with_paced_updates(
    interval: std::time::Duration,
    create_updates: fn(&str) -> Vec<greybel_test_support::game::message_hook::Reply>,
) -> greybel_test_support::game::message_hook::MockMessageHook {
    start_game_hook_with_key_log(interval, create_updates, None)
}

pub fn start_game_hook_with_key_log(
    interval: std::time::Duration,
    create_updates: fn(&str) -> Vec<greybel_test_support::game::message_hook::Reply>,
    key_log: Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>,
) -> greybel_test_support::game::message_hook::MockMessageHook {
    use std::sync::Arc;

    use greybel_test_support::game::message_hook::{MockMessageHook, Reply};
    use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
    use greyhack_message_hook_client::protocol::provider::{
        ContextCompletionRpc, ContextCreationRpc, MessageHookNotification, StatusRpc,
        TerminalImageRpc, TerminalImageSupportRpc, TerminalKeyCaptureRpc,
    };
    use typedef_core::Bytes;

    MockMessageHook::start(
        Arc::new(move |request| match request {
            MessageHookNotification::TerminalKeysRpc(keys) if key_log.is_some() => {
                if keys.has_key_state {
                    let presses: Vec<String> =
                        keys.presses.iter().map(|key| format!("+{key}")).collect();
                    let active_keys: Vec<String> =
                        keys.active_keys.iter().map(ToString::to_string).collect();
                    let entry = format!("{} {}", presses.join(""), active_keys.join(","));

                    if let Some(log) = &key_log {
                        log.lock()
                            .expect("the key log")
                            .push(entry.trim().to_owned());
                    }
                }

                vec![MockMessageHook::create_reply(TerminalKeyCaptureRpc {
                    context_id: keys.context_id.to_string().into(),
                    has_key_capture: true,
                })]
            }
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: true,
                    plugin_version: PLUGIN_VERSION.into(),
                    game_version: "0.9".into(),
                })]
            }
            MessageHookNotification::TerminalImageCapabilityRpc(_) => {
                vec![MockMessageHook::create_reply(TerminalImageSupportRpc {
                    version: 1,
                    graphics_available: true,
                })]
            }
            MessageHookNotification::TerminalFrameConfigRpc(request) => {
                vec![MockMessageHook::create_reply(TerminalImageRpc {
                    context_id: request.context_id.to_string().into(),
                    time_microseconds: 0,
                    png: Bytes(crate::support::code::create_png([0, 0, 0])),
                    error_message: "".into(),
                })]
            }
            MessageHookNotification::CreateContextRpc(request) => {
                let context_id = request.context_id.to_string();
                let updates = create_updates(&context_id);
                let completion = MockMessageHook::create_reply(ContextCompletionRpc {
                    context_id: context_id.clone().into(),
                    is_failed: false,
                    covered_microseconds: None,
                });
                let update_reply: Reply = Box::new(move |channel| {
                    let channel = channel.clone();

                    tokio::task::spawn_local(async move {
                        for update in updates {
                            update(&channel);
                            tokio::time::sleep(interval).await;
                        }

                        completion(&channel);
                    });
                });

                vec![
                    MockMessageHook::create_reply(ContextCreationRpc {
                        context_id: context_id.into(),
                        terminal_pid: 42,
                        streaming_modes: None,
                    }),
                    update_reply,
                ]
            }
            _ => Vec::new(),
        }),
        None,
    )
}

pub fn start_game_hook_with_output(
    output: String,
) -> greybel_test_support::game::message_hook::MockMessageHook {
    use std::sync::Arc;

    use greybel_test_support::game::message_hook::MockMessageHook;
    use greyhack_message_hook_client::Payload as _;
    use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
    use greyhack_message_hook_client::protocol::provider::{
        ContextCompletionRpc, ContextCreationRpc, MessageHookNotification, PrintSentClientRpc,
        StatusRpc, TerminalImageSupportRpc,
    };
    use typedef_core::Bytes;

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
            MessageHookNotification::TerminalImageCapabilityRpc(_) => {
                vec![MockMessageHook::create_reply(TerminalImageSupportRpc {
                    version: 1,
                    graphics_available: false,
                })]
            }
            MessageHookNotification::CreateContextRpc(request) => {
                let context_id = request.context_id.to_string();

                vec![
                    MockMessageHook::create_reply(ContextCreationRpc {
                        context_id: context_id.clone().into(),
                        terminal_pid: 42,
                        streaming_modes: None,
                    }),
                    MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text(&output),
                        replace_text: false,
                        window_pid: 42,
                    }),
                    MockMessageHook::create_reply(ContextCompletionRpc {
                        context_id: context_id.into(),
                        is_failed: false,
                        covered_microseconds: None,
                    }),
                ]
            }
            _ => Vec::new(),
        }),
        None,
    )
}

pub fn start_game_hook_with_window_cover(
    window_cover_microseconds: i64,
    is_complete: bool,
) -> greybel_test_support::game::message_hook::MockMessageHook {
    use std::sync::Arc;
    use std::time::Duration;

    use greybel_test_support::game::message_hook::{MockMessageHook, Reply};
    use greyhack_message_hook_client::Payload as _;
    use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
    use greyhack_message_hook_client::protocol::provider::{
        ContextCompletionRpc, ContextCreationRpc, ContextDisposalRpc, MessageHookNotification,
        PrintSentClientRpc, StatusRpc, TerminalImageSupportRpc,
    };
    use typedef_core::Bytes;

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
            MessageHookNotification::TerminalImageCapabilityRpc(_) => {
                vec![MockMessageHook::create_reply(TerminalImageSupportRpc {
                    version: 1,
                    graphics_available: false,
                })]
            }
            MessageHookNotification::CreateContextRpc(request) => {
                let context_id = request.context_id.to_string();
                let mut replies = vec![
                    MockMessageHook::create_reply(ContextCreationRpc {
                        context_id: context_id.clone().into(),
                        terminal_pid: 42,
                        streaming_modes: None,
                    }),
                    MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text("from the game"),
                        replace_text: false,
                        window_pid: 42,
                    }),
                ];

                if is_complete {
                    let completion = MockMessageHook::create_reply(ContextCompletionRpc {
                        context_id: context_id.into(),
                        is_failed: false,
                        covered_microseconds: Some(window_cover_microseconds),
                    });
                    let completion_reply: Reply = Box::new(move |channel| {
                        let channel = channel.clone();

                        tokio::task::spawn_local(async move {
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            completion(&channel);
                        });
                    });

                    replies.push(completion_reply);
                }

                replies
            }
            MessageHookNotification::DisposeContextRpc(request) if !is_complete => {
                vec![MockMessageHook::create_reply(ContextDisposalRpc {
                    context_id: request.context_id.to_string().into(),
                    covered_microseconds: Some(window_cover_microseconds),
                })]
            }
            _ => Vec::new(),
        }),
        None,
    )
}

pub fn read_listed_keys(text: &str) -> Vec<String> {
    list_keys(text)
        .map(|line| {
            line.split(" at ")
                .next()
                .and_then(|key| key.split(" from ").next())
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

pub fn read_key_lines(text: &str) -> Vec<String> {
    list_keys(text).map(str::to_owned).collect()
}

pub fn read_key_clock_start(text: &str) -> f64 {
    text.split(", which came at ")
        .nth(1)
        .and_then(|tail| tail.split(" s)").next())
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or_else(|| panic!("the key list states when keys_from came: {text}"))
}

fn list_keys(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .skip_while(|line| {
            !line.starts_with("Keys read by the program, in seconds since the program started")
                && !line.starts_with("Keys sent to Grey Hack, in seconds since the program started")
        })
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(str::trim)
}

pub const KEY_LOG_CODE: &str = r#"#import greybel from "greybel:util"
capture = 0
if params.indexOf("--vanilla") == null then capture = greybel.init
print("ready")
log = []
last = ""
t0 = time
while time - t0 < 3
	if capture then
		presses = ""
		for press in greybel.key_history
			presses = presses + "+" + press.key
		end for
		active = greybel.active_keys.join(",")
		if presses != "" or active != last then
			log.push(presses + "[" + active + "]")
			last = active
		end if
	else
		key = poll_input
		if key != "" and key != last then log.push(key)
		if key != "" then last = key
	end if
	wait(0.01)
end while
print("log " + log.join("|"))
"#;

pub fn create_key_overlap_schedule(key: &str, other: &str) -> serde_json::Value {
    serde_json::json!([
        { "key": key, "at_seconds": 1.0, "duration_seconds": 1.0 },
        { "key": other, "at_seconds": 1.3, "duration_seconds": 0.2 }
    ])
}

pub fn assert_single_key_log(text: &str, key: &str, other: &str) {
    assert!(text.contains(&format!("\nlog {key}|{other}\n")), "{text}");
    assert_eq!(
        read_listed_texts(text),
        [format!("{key:?}"), format!("{other:?}")],
        "{text}"
    );

    let release_time: f64 = text
        .split(&format!("\n  {key:?} went up at "))
        .nth(1)
        .and_then(|tail| tail.split(&format!(" s when {other:?} went down")).next())
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or_else(|| panic!("{key:?} went up when {other:?} went down: {text}"));

    assert!(
        (release_time - read_key_clock_start(text) - 1.3).abs() < 0.015,
        "{text}"
    );
}

pub fn assert_key_capture_log(text: &str, key: &str, other: &str) {
    let log: Vec<&str> = text
        .lines()
        .find_map(|line| line.strip_prefix("log "))
        .unwrap_or_else(|| panic!("no log in {text}"))
        .split('|')
        .collect();
    let presses: Vec<&str> = log
        .iter()
        .flat_map(|entry| entry.split('[').next().unwrap_or_default().split('+'))
        .filter(|press| !press.is_empty())
        .collect();
    let other_entry = log
        .iter()
        .find(|entry| entry.starts_with(&format!("+{other}[")))
        .unwrap_or_else(|| panic!("{other} is never pressed: {text}"));
    let other_index = log
        .iter()
        .position(|entry| entry == other_entry)
        .unwrap_or(0);

    assert_eq!(presses, [key, other], "{text}");
    assert!(other_entry.contains(&format!("[{key}")), "{text}");
    assert!(
        log[other_index..].contains(&format!("[{key}]").as_str())
            || other_entry.ends_with(&format!("[{key}]")),
        "{text}"
    );
    assert_eq!(log.last(), Some(&"[]"), "{text}");
    assert_eq!(
        read_listed_texts(text),
        [format!("{key:?}"), format!("{other:?}")],
        "{text}"
    );
    assert!(!text.contains("one at a time"), "{text}");
}

fn read_listed_texts(text: &str) -> Vec<String> {
    read_listed_keys(text)
        .into_iter()
        .map(|key| key.split(" (").next().unwrap_or_default().to_owned())
        .collect()
}
