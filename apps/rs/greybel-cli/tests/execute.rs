use std::sync::Arc;

use greybel_test_support::game::message_hook::MockMessageHook;
use greybel_test_support::port::PortProbe;
use greyhack_message_hook_client::Payload;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
use greyhack_message_hook_client::protocol::provider::{
    ContextCompletionRpc, ContextCreationRpc, MessageHookNotification, PrintSentClientRpc,
    StatusRpc, TerminalImageSupportRpc,
};
use typedef_core::Bytes;

use crate::support::{Project, world};

#[test]
fn should_run_a_program_with_its_params_imports_and_variables() {
    let project = Project::new(&[
        (
            "main.src",
            "import_code(\"lib.src\")\nprint(\"<b>\" + double(params[0].to_int) + \"</b> \" + #envar NAME)",
        ),
        (
            "lib.src",
            "double = function(x)\n  return x * 2\nend function",
        ),
    ]);

    let run = project.run(&["execute", "main.src", "-p", "21", "-vr", "NAME=Grey"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "42 Grey\n");
}

#[test]
fn should_interpret_terminal_extension_lines() {
    let project = Project::new(&[(
        "main.src",
        "#import greybel from \"greybel:util\"\n#import term from \"greybel:terminal\"\n#import scene from \"greybel:scene\"\nprint(\"one\")\nprint(\"two\")\nterm.replace_line(0, \"done\")\nview = scene.Scene.create(0, 0, 1, 1)\ngreybel.flush",
    )]);

    let run = project.run(&["execute", "main.src"], "");

    assert!(run.success(), "{run:?}");
    assert!(!run.stdout().contains("\u{1b}]gb;"), "{run:?}");
    assert!(run.stdout().ends_with("one\ndone\n\n"), "{run:?}");
}

#[cfg(unix)]
#[test]
fn should_draw_the_scene_above_the_printed_lines_in_a_terminal() {
    let project = Project::new(&[(
        "main.src",
        "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\ngreybel.init\nview = \
         scene.Scene.create(0, 0, 40, 20, 1, \"ff0000\")\nview.show\nprint(\"done\")\nwait(0.5)",
    )]);

    let run = project.run_in_terminal(&["execute", "main.src"]);
    let stdout = run.stdout();
    let red_row = format!("\u{1b}[38;2;255;0;0m\u{1b}[48;2;255;0;0m{}", "▀".repeat(80));

    assert!(run.success(), "{run:?}");
    assert!(
        stdout.contains(&format!("\u{1b}[20;1H\u{1b}[0m\u{1b}[2K{red_row}")),
        "{stdout:?}"
    );
    assert!(
        stdout.contains("\u{1b}[21;1H\u{1b}[0m\u{1b}[2Kdone"),
        "{stdout:?}"
    );
}

#[test]
fn should_report_the_terminal_extension_unavailable_without_features() {
    let project = Project::new(&[(
        "main.src",
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
    )]);

    let run = project.run(&["execute", "main.src", "--features"], "");

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().contains("available 0"), "{run:?}");
}

#[test]
fn should_report_the_terminal_extension_available_with_the_feature() {
    let project = Project::new(&[(
        "main.src",
        "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
    )]);

    let run = project.run(
        &["execute", "main.src", "--features", "terminal-extension"],
        "",
    );

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "available 1\n");
}

#[test]
fn should_print_terminal_extension_lines_as_text_without_features() {
    let project = Project::new(&[(
        "main.src",
        "#import term from \"greybel:terminal\"\nprint(\"one\")\nterm.replace_line(0, \"done\")",
    )]);

    let run = project.run(&["execute", "main.src", "--features"], "");

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().contains("\u{1b}]gb;"), "{run:?}");
}

#[test]
fn should_give_the_admin_object_through_greybel_admin() {
    let project = Project::new(&[(
        "main.src",
        "#import admin from \"greybel:admin\"\nprint(typeof(admin) + \" \" + typeof(admin.networks))",
    )]);

    let run = project.run(&["execute", "main.src"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "admin list\n");
}

#[test]
fn should_run_the_first_entry_of_greybel_json_with_its_settings() {
    let project = Project::new(&[
        (
            "main.src",
            "print(params.join(\",\") + \" \" + #envar NAME)",
        ),
        ("run.env", "NAME=Grey"),
        (
            "greybel.json",
            r#"{
                "entries": ["main.src"],
                "run": { "params": ["a", "b"], "variables": { "files": ["run.env"] } }
            }"#,
        ),
    ]);

    let run = project.run(&["execute"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "a,b Grey\n");
}

#[test]
fn should_run_as_the_user_of_greybel_json_or_the_option() {
    let project = Project::new(&[
        ("main.src", "print(active_user + \" \" + home_dir)"),
        (
            "greybel.json",
            r#"{ "entries": ["main.src"], "run": { "user": "Root" } }"#,
        ),
    ]);

    let root = project.run(&["execute"], "");
    let user = project.run(&["execute", "--user", "user"], "");

    assert!(root.success(), "{root:?}");
    assert_eq!(root.stdout(), "root /root\n");
    assert_eq!(user.stdout(), "test /home/test\n");
}

#[test]
fn should_read_input_from_the_terminal() {
    let project = Project::new(&[(
        "main.src",
        "name = user_input(\"Name: \")\nprint(\"hi \" + name)",
    )]);

    let run = project.run(&["execute", "main.src"], "Ada\n");

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().ends_with("hi Ada\n"), "{run:?}");
}

#[test]
fn should_report_a_runtime_error_with_its_stack() {
    let project = Project::new(&[("main.src", "f = function()\n  return {}.x\nend function\nf")]);

    let run = project.run(&["execute", "main.src"], "");

    assert!(!run.success(), "{run:?}");
    assert!(run.stderr().starts_with("Runtime error: "), "{run:?}");
    assert!(run.stderr().contains("at main.src:2:"), "{run:?}");
}

#[test]
fn should_debug_at_debugger_statements_and_breakpoints() {
    let project = Project::new(&[(
        "main.src",
        "x = 1\ndebugger\ny = x + 1\nprint(y)\nprint(\"end\")",
    )]);

    let run = project.run(
        &["execute", "main.src", "-d", "--break", "main.src:4"],
        "x * 10\nvars\ncontinue\ny = 5\nc\n",
    );
    let stdout = run.stdout();

    assert!(run.success(), "{run:?}");
    assert!(
        stdout.contains("Stopped (debugger statement) at main.src:2:1."),
        "{run:?}"
    );
    assert!(stdout.contains("] > 10\n"), "{run:?}");
    assert!(stdout.contains("  x = 1\n"), "{run:?}");
    assert!(
        stdout.contains("Stopped (breakpoint) at main.src:4:1."),
        "{run:?}"
    );
    assert!(stdout.ends_with("5\nend\n"), "{run:?}");
}

#[test]
fn should_run_programs_of_separate_processes_in_the_world_of_a_game_server() {
    let address = world::serve();
    let project = Project::new(&[
        (
            "write.src",
            "computer = get_shell.host_computer\ncomputer.touch(home_dir, \"shared.txt\")\ncomputer.File(home_dir + \"/shared.txt\").set_content(\"from the writer\")",
        ),
        (
            "read.src",
            "print(get_shell.host_computer.File(home_dir + \"/shared.txt\").get_content)",
        ),
    ]);

    let write = project.run(&["execute", "write.src", "--world", &address], "");
    let read = project.run(&["execute", "read.src", "--world", &address], "");

    assert!(write.success(), "{write:?}");
    assert!(read.success(), "{read:?}");
    assert_eq!(read.stdout(), "from the writer\n");
}

#[test]
fn should_run_programs_of_separate_processes_as_daemon_tasks_in_the_shared_world() {
    let port = PortProbe::find().to_string();
    let project = Project::new(&[
        (
            "write.src",
            "computer = get_shell.host_computer\ncomputer.touch(home_dir, \"shared.txt\")\ncomputer.File(home_dir + \"/shared.txt\").set_content(\"from the writer\")",
        ),
        (
            "read.src",
            "print(get_shell.host_computer.File(home_dir + \"/shared.txt\").get_content)",
        ),
    ]);
    let worlds = project.path("worlds");
    let options = [
        "--daemon-port",
        &port,
        "--daemon-idle-timeout",
        "4",
        "--world-idle-timeout",
        "2",
    ];

    let write =
        project.run_in_machine_world(&[&["execute", "write.src"][..], &options].concat(), &worlds);
    let read =
        project.run_in_machine_world(&[&["execute", "read.src"][..], &options].concat(), &worlds);

    assert!(write.success(), "{write:?}");
    assert!(read.success(), "{read:?}");
    assert_eq!(read.stdout(), "from the writer\n");
    assert!(worlds.join("worlds.json").exists(), "the world is saved");

    let tasks = project.run_in_machine_world(
        &["daemon", "tasks", "--all", "--daemon-port", &port],
        &worlds,
    );
    let stop_result = project.run_in_machine_world(&["daemon", "stop", "--port", &port], &worlds);

    assert_eq!(
        tasks.stdout().matches("greybel run").count(),
        2,
        "the daemon ran both runtimes: {tasks:?}"
    );
    assert!(
        tasks.stdout().contains("World of seed \"test\""),
        "{tasks:?}"
    );
    assert!(stop_result.success(), "{stop_result:?}");
}

#[test]
fn should_manage_the_daemon_on_the_port_of_the_environment_variable() {
    let project = Project::new(&[("main.src", "print(\"done\")")]);

    let run = project.run(&["execute", "main.src"], "");
    let tasks = project.run(&["daemon", "tasks", "--all"], "");
    let stop_result = project.run(&["daemon", "stop"], "");

    assert!(run.success(), "{run:?}");
    assert!(tasks.stdout().contains("greybel run"), "{tasks:?}");
    assert!(stop_result.success(), "{stop_result:?}");
}

#[test]
fn should_save_a_screenshot_of_the_terminal_window() {
    let project = Project::new(&[("main.src", "print(\"<color=#FF0000>red</color>\")")]);

    let run = project.run(
        &[
            "execute",
            "main.src",
            "--screenshot",
            "out.png",
            "--window-width",
            "300",
            "--window-height",
            "100",
        ],
        "",
    );
    let png = std::fs::read(project.path("out.png")).expect("the screenshot");

    assert!(run.success(), "{run:?}");
    assert_eq!(
        (
            &png[..8],
            u32::from_be_bytes(png[16..20].try_into().expect("width")),
            u32::from_be_bytes(png[20..24].try_into().expect("height")),
        ),
        (&b"\x89PNG\r\n\x1a\n"[..], 300, 100)
    );
}

#[test]
fn should_use_a_simulator_screenshot_when_the_game_has_no_graphics_device() {
    let hook = MockMessageHook::start(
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
                        zip_output: Bytes::from_text("from the game"),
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
    );
    let port = hook.port.to_string();
    let project = Project::new(&[("main.src", "print(\"simulator\")")]);

    let run = project.run(
        &[
            "execute",
            "main.src",
            "--env-type",
            "in-game",
            "--port",
            &port,
            "--screenshot",
            "out.png",
        ],
        "",
    );

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().contains("from the game"), "{run:?}");
    assert!(
        run.stderr().contains(
            "Screenshot drawn by the simulator: Grey Hack runs without a graphics device"
        ),
        "{run:?}"
    );
    assert_eq!(
        std::fs::read(project.path("out.png")).expect("the screenshot")[..8],
        b"\x89PNG\r\n\x1a\n"[..]
    );
}

#[test]
fn should_note_how_long_the_game_window_was_covered() {
    let hook = MockMessageHook::start(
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
            MessageHookNotification::CreateContextRpc(request) => {
                let context_id = request.context_id.to_string();

                vec![
                    MockMessageHook::create_reply(ContextCreationRpc {
                        context_id: context_id.clone().into(),
                        terminal_pid: 42,
                        streaming_modes: None,
                    }),
                    MockMessageHook::create_reply(ContextCompletionRpc {
                        context_id: context_id.into(),
                        is_failed: false,
                        covered_microseconds: Some(1_500_000),
                    }),
                ]
            }
            _ => Vec::new(),
        }),
        None,
    );
    let port = hook.port.to_string();
    let project = Project::new(&[("main.src", "print(1)")]);

    let run = project.run(
        &[
            "execute",
            "main.src",
            "--env-type",
            "in-game",
            "--port",
            &port,
        ],
        "",
    );

    assert!(run.success(), "{run:?}");
    assert!(
        run.stderr().contains(
            "Grey Hack's window was covered for 1.5 s of this 1.5 s run; macOS can then slow the game to about one \
             frame per second, which affects frame times, request times and screenshots. Keep the window visible for \
             measurements."
        ),
        "{run:?}"
    );
}

#[test]
fn should_refuse_to_run_in_a_multiplayer_game() {
    let hook = MockMessageHook::start(
        Arc::new(|request| match request {
            MessageHookNotification::HealthCheckRpc(_) => {
                vec![MockMessageHook::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player: false,
                    plugin_version: PLUGIN_VERSION.into(),
                    game_version: "0.9".into(),
                })]
            }
            _ => Vec::new(),
        }),
        None,
    );
    let port = hook.port.to_string();
    let project = Project::new(&[("main.src", "print(1)")]);

    let run = project.run(
        &[
            "execute",
            "main.src",
            "--env-type",
            "in-game",
            "--port",
            &port,
        ],
        "",
    );

    assert!(!run.success(), "{run:?}");
    assert!(
        run.stderr()
            .contains("Running programs in Grey Hack needs a single-player game"),
        "{run:?}"
    );
}

#[test]
fn should_refuse_greybel_admin_in_the_game() {
    let hook = MockMessageHook::start(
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
    );
    let port = hook.port.to_string();
    let project = Project::new(&[(
        "main.src",
        "#import admin from \"greybel:admin\"\nprint(admin.seed)",
    )]);

    let run = project.run(
        &[
            "execute",
            "main.src",
            "--env-type",
            "in-game",
            "--port",
            &port,
        ],
        "",
    );

    assert!(!run.success(), "{run:?}");
    assert!(
        run.stderr().contains(
            "`greybel:admin` exists only in Greybel's simulator; a build for Grey Hack or a run in the game can't \
             import it."
        ),
        "{run:?}"
    );
}

#[test]
fn should_warn_when_output_limit_discards_characters() {
    let project = Project::new(&[("main.src", "print(\"a\" * 100000)\nprint(\"b\" * 70000)")]);

    let run = project.run(&["execute", "main.src"], "");

    assert!(
        run.stderr()
            .contains("Grey Hack discards the oldest 10000 characters of output"),
        "{run:?}"
    );
}
