use std::time::Duration;

use greybel_deploy::{DeployLine, DeploySession};
use greybel_source_map::{Location, SourceMap};
use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::Game;
use greyhack_message_hook_client::protocol::read_game_version;
use greyhack_message_hook_client::{
    Breakpoint, DebugEntry, DebugFrame, Evaluation, GreybelNotification, Payload, StepMode,
};

use crate::support::game::{
    FILEPATH, create_breakpoint_context, create_script_options, resume_to_end, run_to_end,
    wait_for_breakpoint, wait_for_disposal,
};

#[tokio::test]
async fn should_report_a_single_player_game_on_a_health_check() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let status = client.health_check().await.unwrap();

    client.shutdown().await;
    assert!(status.has_player_client);
    assert!(status.is_single_player);
    assert_eq!(status.game_version, read_game_version());
}

#[tokio::test]
async fn should_measure_the_terminal_text_area_of_new_and_maximised_windows() {
    let (_game, client) =
        Game::start_with_display_and_player(env!("CARGO_TARGET_TMPDIR"), GameDisplay::Offscreen)
            .await;
    let report = client.terminal_size().await.unwrap();

    client.shutdown().await;
    assert!(
        report.default_width > 200 && report.default_height > 100,
        "{report:?}"
    );
    assert!(
        report.maximum_width > report.default_width
            && report.maximum_height > report.default_height,
        "{report:?}"
    );
}

#[tokio::test]
async fn should_print_what_a_script_prints_on_the_games_computer() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let context = client
        .create_context(create_script_options(
            "print(\"hello \" + (1 + 1))\nprint(typeof(get_shell.host_computer))",
        ))
        .await
        .unwrap();
    let run = run_to_end(&context).await;

    client.shutdown().await;
    assert_eq!(run.output(), "hello 2\ncomputer");
    assert!(!run.completion.is_failed);
}

#[tokio::test]
async fn should_report_the_players_streaming_modes_by_their_game_names() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let context = client
        .create_context(create_script_options("print(1)"))
        .await
        .unwrap();
    let modes = context.streaming_modes().to_vec();
    let run = run_to_end(&context).await;

    client.shutdown().await;
    assert!(!run.completion.is_failed);
    assert!(
        modes
            .iter()
            .all(|mode| ["IP", "URL", "EMAIL", "BANK"].contains(&mode.as_str())),
        "{modes:?}"
    );
}

#[tokio::test]
async fn should_name_the_files_a_script_was_built_from_by_its_source_map() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let mut options = create_script_options("x = 1\ny = [1][5]");

    options.source_map = SourceMap::from_lines([
        Some(Location::new("/project/main.src", 1)),
        Some(Location::new("/project/lib.src", 7)),
    ]);

    let context = client.create_context(options).await.unwrap();
    let run = run_to_end(&context).await;

    client.shutdown().await;
    assert!(
        run.output()
            .contains("Runtime Error: Index Error: list index (5) out of range (-1 to 0) [/project/lib.src line 7]"),
        "{}",
        run.output()
    );
    assert!(run.completion.is_failed);
}

#[tokio::test]
async fn should_read_debugger_as_a_name_in_strict_mode() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let mut options = create_script_options("debugger = 2\nprint debugger");

    options.strict_mode = true;

    let context = client.create_context(options).await.unwrap();
    let run = run_to_end(&context).await;

    client.shutdown().await;
    assert_eq!(run.output(), "2");
    assert!(!run.completion.is_failed);
}

#[tokio::test]
async fn should_report_a_script_that_fails() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let context = client
        .create_context(create_script_options("print(1)\nexit(nope.length)"))
        .await
        .unwrap();
    let run = run_to_end(&context).await;

    client.shutdown().await;

    let output = run.output();

    assert!(output.starts_with("1\n"), "output {output}");
    assert!(
        output.contains("Undefined Identifier: 'nope'"),
        "output {output}"
    );
    assert!(run.completion.is_failed, "output {output}");
}

#[tokio::test]
async fn should_stop_at_a_breakpoint_with_the_scripts_variables() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let (context, mut events) =
        create_breakpoint_context(&client, "x = 41\nx = x + 1\nprint(x)", 2).await;
    let breakpoint = wait_for_breakpoint(&mut events).await;
    let state = context.request_runtime_state().await.unwrap();
    let run = resume_to_end(&context).await;

    client.shutdown().await;
    assert_eq!(breakpoint.line_num, 2);
    assert_eq!(breakpoint.filepath, FILEPATH);
    assert_eq!(
        state.variables.get("x").map(String::as_str),
        Some("41"),
        "variables {:?}",
        state.variables
    );
    assert_eq!(run.output(), "42");
}

#[tokio::test]
async fn should_step_into_the_next_line() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let (context, mut events) =
        create_breakpoint_context(&client, "x = 1\nx = x + 1\nprint(x)", 1).await;
    let first = wait_for_breakpoint(&mut events).await;

    context.step(StepMode::Into).await.unwrap();

    let second = wait_for_breakpoint(&mut events).await;
    let run = resume_to_end(&context).await;

    client.shutdown().await;
    assert_eq!((first.line_num, second.line_num), (1, 2));
    assert_eq!(run.output(), "2");
}

#[tokio::test]
async fn should_run_code_injected_at_a_breakpoint() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let (context, mut events) =
        create_breakpoint_context(&client, "x = 1\nx = x + 1\nprint(x)", 2).await;

    wait_for_breakpoint(&mut events).await;
    context.inject_code("x = 10").await.unwrap();
    wait_for_breakpoint(&mut events).await;

    let run = resume_to_end(&context).await;

    client.shutdown().await;
    assert_eq!(run.output(), "11");
}

#[tokio::test]
async fn should_dispose_a_context_as_soon_as_it_is_created() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let context = client
        .create_context(create_script_options("while true\n  wait(0.1)\nend while"))
        .await
        .unwrap();
    let mut events = context.events();

    context.dispose().await.unwrap();

    let disposal = wait_for_disposal(&mut events).await;

    client.shutdown().await;
    assert_eq!(disposal.context_id, context.id());
}

#[tokio::test]
async fn should_dispose_a_running_context() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let context = client
        .create_context(create_script_options(
            "print(\"running\")\nwhile true\n  wait(0.1)\nend while",
        ))
        .await
        .unwrap();
    let mut events = context.events();

    while !matches!(
        events.receive().await,
        Some(GreybelNotification::PrintSentClientRpc(_))
    ) {}

    context.dispose().await.unwrap();

    let disposal = wait_for_disposal(&mut events).await;

    client.shutdown().await;
    assert_eq!(disposal.context_id, context.id());
}

#[tokio::test]
async fn should_relay_the_hidden_prompts_and_progress_lines_of_a_deploy_script() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let script = "line = function(body)\n\treturn char(27) + \"]gb;\" + body + char(7)\nend function\n\
         print(line(\"0,0,1|1|x\") + char(10) + \"sentence\")\n\
         input = user_input(\"<size=0>\" + line(\"0,0,0||\") + \"</size>\", 0, 0, 0, 0)\n\
         print(\"got \" + input)";
    let deployment = client.start_deployment(script, &[], None).await.unwrap();
    let mut prompts = Vec::new();
    let mut progress = Vec::new();
    let end = deployment
        .run(
            Duration::from_secs(60),
            |prompt| {
                prompts.push(prompt.to_owned());

                Ok::<_, ()>("abc".to_owned())
            },
            |line| progress.push(line.to_owned()),
        )
        .await
        .unwrap()
        .unwrap();

    client.shutdown().await;

    assert_eq!(prompts, ["\u{1b}]gb;0,0,0||\u{7}"]);
    assert_eq!(progress, ["\u{1b}]gb;0,0,1|1|x\u{7}"]);
    assert_eq!(end.error_message, "");
    assert!(
        end.output.contains("sentence") && end.output.contains("got abc"),
        "{}",
        end.output
    );
    assert!(!end.output.contains("]gb;"), "{}", end.output);
}

#[tokio::test]
async fn should_deliver_an_input_of_the_part_limit_in_characters_gzip_cant_shrink() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let mut random = fastrand::Rng::with_seed(31);
    let input: String = (0..DeployLine::PART_LIMIT / 3)
        .map(|_| char::from_u32(random.u32(0x4000..0xC000)).expect("a character"))
        .collect();
    let script = "line = function(body)\n\treturn \"<size=0>\" + char(27) + \"]gb;\" + body + char(7) + \"</size>\"\nend function\n\
         input = user_input(line(\"\"), 0, 0, 0, 0)\n\
         user_input(line(input.len + \",\" + md5(input)), 0, 0, 0, 0)";
    let deployment = client.start_deployment(script, &[], None).await.unwrap();
    let mut prompts = Vec::new();
    let mut sent = None;
    let mut duration = None;
    let end = deployment
        .run(
            Duration::from_secs(120),
            |prompt| {
                prompts.push(prompt.to_owned());

                if prompts.len() == 1 {
                    sent = Some(std::time::Instant::now());

                    return Ok::<_, ()>(input.clone());
                }

                duration = sent.map(|start| start.elapsed());

                Ok(String::new())
            },
            |_| {},
        )
        .await
        .unwrap()
        .unwrap();

    client.shutdown().await;
    eprintln!(
        "an input of {} bytes ({} characters) reached the script in {:?}",
        input.len(),
        input.chars().count(),
        duration.expect("the second prompt")
    );

    assert!(input.len() <= DeployLine::PART_LIMIT);
    assert_eq!(end.error_message, "");
    assert_eq!(
        prompts.last().cloned(),
        Some(format!(
            "\u{1b}]gb;{},{}\u{7}",
            input.chars().count(),
            DeploySession::hash(&input)
        ))
    );
}

#[tokio::test]
async fn should_step_over_into_and_out_of_calls_with_each_frames_variables() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let source =
        "f = function(x)\n  y = x * 2\n  return y\nend function\na = f(1)\nb = f(a)\nprint(b)";
    let (context, mut events) = create_breakpoint_context(&client, source, 5).await;
    let mut lines = vec![wait_for_breakpoint(&mut events).await.line_num];

    context.step(StepMode::Over).await.unwrap();
    lines.push(wait_for_breakpoint(&mut events).await.line_num);
    context.step(StepMode::Into).await.unwrap();

    let inside = wait_for_breakpoint(&mut events).await;

    lines.push(inside.line_num);
    context.step(StepMode::Over).await.unwrap();
    lines.push(wait_for_breakpoint(&mut events).await.line_num);
    context.step(StepMode::Out).await.unwrap();
    lines.push(wait_for_breakpoint(&mut events).await.line_num);

    let run = resume_to_end(&context).await;

    client.shutdown().await;
    assert_eq!(lines, [5, 6, 2, 3, 7]);

    let frames: Vec<DebugFrame> = inside.frames.decode_json().expect("the frames");
    let names: Vec<(&str, i32)> = frames
        .iter()
        .map(|frame| (frame.name.as_str(), frame.line_num))
        .collect();

    assert_eq!(names, [("function test.src:2", 2), ("test.src", 6)]);

    let locals: Vec<(&str, &str)> = frames[0]
        .locals
        .iter()
        .map(|local| (local.name.as_str(), local.value.text.as_str()))
        .collect();

    assert_eq!(locals, [("x", "2")]);
    assert!(
        frames[1]
            .locals
            .iter()
            .any(|local| local.name == "a" && local.value.text == "2")
    );
    assert_eq!(run.output(), "4");
}

#[tokio::test]
async fn should_show_the_items_of_lists_and_maps() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let source = "data = {\"name\": \"neo\", \"items\": [1, [2]]}\nprint(data.name)";
    let (context, mut events) = create_breakpoint_context(&client, source, 2).await;
    let breakpoint = wait_for_breakpoint(&mut events).await;

    resume_to_end(&context).await;
    client.shutdown().await;

    let globals: Vec<DebugEntry> = breakpoint.globals.decode_json().expect("the globals");
    let data = globals
        .iter()
        .find(|entry| entry.name == "data")
        .expect("data");

    assert_eq!(data.value.type_name, "map");

    let entries: Vec<(&str, Option<&str>, &str)> = data
        .value
        .children
        .iter()
        .map(|entry| {
            (
                entry.name.as_str(),
                entry.accessor.as_deref(),
                entry.value.text.as_str(),
            )
        })
        .collect();

    assert_eq!(
        entries,
        [
            ("name", Some("[\"name\"]"), "\"neo\""),
            ("items", Some("[\"items\"]"), "[1, [2]]")
        ]
    );

    let nested = &data.value.children[1].value.children[1].value;

    assert_eq!(
        (
            nested.type_name.as_str(),
            nested.children[0].value.text.as_str()
        ),
        ("list", "2")
    );
}

#[tokio::test]
async fn should_stop_at_a_breakpoint_set_while_the_program_runs() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let mut options = create_script_options("wait(2)\nprint(1)\nprint(2)");

    options.debug_mode = true;

    let context = client.create_context(options).await.unwrap();
    let mut events = context.events();

    context
        .set_breakpoints(&[Breakpoint {
            filepath: FILEPATH.to_owned(),
            line_num: 3,
        }])
        .await
        .unwrap();

    let mut prints = Vec::new();
    let mut stop_line = None;

    loop {
        match events.receive().await.expect("the context runs") {
            GreybelNotification::PrintSentClientRpc(print) => {
                prints.push(print.zip_output.decode_text())
            }
            GreybelNotification::ContextBreakpointRpc(breakpoint) => {
                stop_line = Some(breakpoint.line_num);
                context
                    .set_debug_mode(false)
                    .await
                    .expect("the debug mode is turned off");
            }
            GreybelNotification::ContextCompletionRpc(_) => break,
            _ => {}
        }
    }

    client.shutdown().await;
    assert_eq!(stop_line, Some(3));
    assert_eq!(prints.join("\n"), "1\n2");
}

#[tokio::test]
async fn should_evaluate_code_where_the_program_stopped() {
    let (_game, client) = Game::start_with_player(env!("CARGO_TARGET_TMPDIR")).await;
    let source = "f = function(n)\n  return n * 2\nend function\nx = 1\nprint(x)";
    let (context, mut events) = create_breakpoint_context(&client, source, 5).await;

    wait_for_breakpoint(&mut events).await;

    let value = context.evaluate("f(x) * 21").await.unwrap();
    let statements = context.evaluate("x = 5").await.unwrap();
    let invalid = context.evaluate("1 +").await.unwrap();
    let evaluation = context.evaluate("undefined_name + 1").await.unwrap();
    let after = context.evaluate("x").await.unwrap();
    let run = resume_to_end(&context).await;

    client.shutdown().await;

    let Evaluation::Value(value) = value else {
        panic!("expected a value, got {value:?}");
    };

    assert_eq!(
        (value.type_name.as_str(), value.text.as_str()),
        ("number", "42")
    );
    assert_eq!(statements, Evaluation::Statements);
    assert!(matches!(invalid, Evaluation::Failure(_)), "{invalid:?}");
    assert!(
        matches!(&evaluation, Evaluation::Failure(message) if message.contains("undefined_name")),
        "{evaluation:?}"
    );
    assert!(
        matches!(&after, Evaluation::Value(value) if value.text == "5"),
        "{after:?}"
    );
    assert_eq!(run.output(), "5");
}
