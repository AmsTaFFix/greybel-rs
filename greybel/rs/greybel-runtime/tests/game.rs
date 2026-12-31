mod block_scale;
mod class_ids;
mod clear_screen;
mod hook_desktop;
mod images;
mod key_capture;
mod missing_member;
mod module_exports;
mod number_text;
mod parity;
mod player_window;
mod probe;
mod rich_text_mark;
mod runtime_keys;
mod scene_level;
mod scene_memory;
mod scene_screen;
mod script_gui;
mod script_window;
mod snapshot_push;
mod snapshot_section;
mod terminal_extension;
mod transaction;

use std::time::Duration;

use greybel_test_support::game::headless::RUN_TIME;

use crate::support::asset_deploy::{
    ASSET_RUNS, create_asset_harness, create_asset_launch, find_asset_summary,
};
use crate::support::editor::{
    AssetSettings, Continue, Environment, Evaluate, Exit, Launch, Pause, Scopes, SetVariable,
    SourceBreakpoint, StackTrace, StepMode, StopReason,
};
use crate::support::game::{
    request_variables_on_io, run_game_image_test, run_game_test, set_breakpoints_on_io,
};
use crate::support::runtime::{create_breakpoint, create_breakpoints_request, create_stop};
use crate::support::{Harness, LIBRARY, MAIN, create_mock_launch, find_variable};

#[test]
fn should_run_a_program_in_the_game_and_show_what_it_prints() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(
            MAIN,
            "print(\"hello \" + (1 + 1))\nprint(get_shell.host_computer.get_name.len > 0)",
        )]);

        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        assert_eq!(harness.terminal.print_log.borrow().join("\n"), "hello 2\n1");
    });
}

#[test]
fn should_pause_and_resume_a_normal_pausable_program_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "n = 0\nwhile n < 30\n  n = n + 1\n  print(n)\n  wait(0.1)\nend while";
        let mut harness = Harness::new(&[(MAIN, source)]);
        let mut launch = Box::pin(harness.launch_in_game_pausable(port));

        harness
            .wait_on_io(
                tokio::time::sleep(std::time::Duration::from_millis(250)),
                RUN_TIME,
            )
            .await;
        harness.editor.send(&Pause {}).expect("sent");
        harness.stops_on_io(1, RUN_TIME).await;

        let pause_value = harness
            .request_on_io(&Evaluate { code: "n".into() })
            .await
            .expect("evaluated")
            .expect("a counter")
            .value;

        harness
            .wait_on_io(
                tokio::time::sleep(std::time::Duration::from_millis(350)),
                RUN_TIME,
            )
            .await;

        let later_pause_value = harness
            .request_on_io(&Evaluate { code: "n".into() })
            .await
            .expect("evaluated")
            .expect("a counter")
            .value;

        assert_eq!(harness.last_stop().reason, StopReason::Pause);
        assert_eq!(later_pause_value, pause_value);

        harness.editor.send(&Continue {}).expect("sent");
        harness
            .wait_on_io(
                tokio::time::sleep(std::time::Duration::from_millis(250)),
                RUN_TIME,
            )
            .await;
        harness.editor.send(&Pause {}).expect("sent");
        harness.stops_on_io(2, RUN_TIME).await;

        let resume_value = harness
            .request_on_io(&Evaluate { code: "n".into() })
            .await
            .expect("evaluated")
            .expect("a counter")
            .value;
        let pause_count = pause_value.parse::<u32>().expect("a number");
        let resume_count = resume_value.parse::<u32>().expect("a number");

        assert!(
            resume_count > pause_count,
            "{pause_value} then {resume_value}"
        );

        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(output.lines().last(), Some("30"), "{output}");
    });
}

#[test]
fn should_report_the_error_and_source_location_of_a_game_failure() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let main = "import_code(\"/lib.src\")\nprint(1)\npause(0.001)";
        let library = "// helpers\npause = function(seconds)\n  wait(seconds)\nend function";
        let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);

        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;
        let Ok(Exit::Crash { message, stack }) = exit else {
            panic!("expected a failure, got {exit:?}");
        };
        let locations: Vec<(&str, u32)> = stack
            .iter()
            .map(|location| (&*location.uri, location.line))
            .collect();

        assert_eq!(
            message,
            "Runtime Error: wait: time must have a value between 0.01 and 300"
        );
        assert_eq!(locations, [(LIBRARY, 3)]);
    });
}

#[test]
fn should_print_the_runtime_error_of_the_program_in_the_terminal_as_the_game() {
    const LIBRARY_SOURCE: &str =
        "// helpers\nlook = function(value)\n  return value.missing\nend function";
    const LAUNCH_SOURCE: &str = "pc = get_shell.host_computer
pc.touch(home_dir, \"crash.src\")
code = [\"f = function(value)\", \"  return value.missing\", \"end function\", \"print f(null)\"]
pc.File(home_dir + \"/crash.src\").set_content(code.join(char(10)))
get_shell.build(home_dir + \"/crash.src\", home_dir)
print home_dir
get_shell.launch(home_dir + \"/crash\")
print \"after\"";
    // Greybel's hook prints the call stack after the game's line, innermost frame first.
    let runs = [
        (
            "peek = function(value)\n  return value.missing\nend function\nwrap = function(value)\n  return peek(value)\nend function\nprint \"before\"\nprint wrap(null)",
            LIBRARY_SOURCE,
            "before\n<color=red>Runtime Error: Type Error (while attempting to look up missing) [/project/main.src line 2]</color>\n<color=red>  /project/main.src:2</color>\n<color=red>  /project/main.src:5</color>\n<color=red>  /project/main.src:8</color>",
        ),
        (
            "import_code(\"/lib.src\")\nprint \"before\"\nlook(null)",
            LIBRARY_SOURCE,
            "before\n<color=red>Runtime Error: Type Error (while attempting to look up missing) [/project/lib.src line 3]</color>\n<color=red>  /project/lib.src:3</color>\n<color=red>  /project/main.src:3</color>",
        ),
        (
            "print \"before\"\nimport_code(\"/lib.src\")\nprint \"after\"",
            "// top\nvalue = null\nprint value.missing",
            "before\n<color=red>Runtime Error: Type Error (while attempting to look up missing) [/project/lib.src line 3]</color>\n<color=red>  /project/lib.src:3</color>",
        ),
        (
            "peek = function(value)\n  return value.missing\nend function\nx = peek(null)\nprint \"z\"",
            LIBRARY_SOURCE,
            "<color=red>Runtime Error: Type Error (while attempting to look up missing) [/project/main.src line 2]</color>\n<color=red>  /project/main.src:2</color>\n<color=red>  /project/main.src:4</color>",
        ),
        (
            "x = null\nx.y = 1\nprint \"z\"",
            LIBRARY_SOURCE,
            "<color=red>Runtime Error: can't set indexed element of null [/project/main.src line 2]</color>\n<color=red>  /project/main.src:2</color>",
        ),
        (
            LAUNCH_SOURCE,
            LIBRARY_SOURCE,
            "~\n<color=red>Runtime Error: Type Error (while attempting to look up missing) [~/crash line 2]</color>\n<color=red>  ~/crash:2</color>\n<color=red>  ~/crash:4</color>\nafter",
        ),
    ];
    let normalize_home = |log: &[String]| {
        let terminal = log.join("\n");
        let home = terminal
            .split('\n')
            .next()
            .filter(|line| line.starts_with('/'))
            .map(str::to_owned);

        match home {
            Some(home) => terminal.replace(&home, "~"),
            None => terminal,
        }
    };
    let simulator: Vec<String> = runs
        .iter()
        .map(|(main, library, _)| {
            let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);
            let launch = harness.launch(false, false);
            let exit = harness.wait_with_advance(launch, Duration::from_millis(50));

            assert!(
                matches!(exit, Ok(Exit::Crash { .. } | Exit::Completion)),
                "{exit:?}"
            );

            normalize_home(&harness.terminal.print_log.borrow())
        })
        .collect();
    let mut game = Vec::new();
    let game_ref = &mut game;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for (main, library, _) in runs {
            let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);
            let launch = harness.launch_in_game(port, false);
            let exit = harness.wait_on_io(launch, RUN_TIME).await;

            assert!(
                matches!(exit, Ok(Exit::Crash { .. } | Exit::Completion)),
                "{exit:?}"
            );
            game_ref.push(normalize_home(&harness.terminal.print_log.borrow()));
        }
    });

    for ((_, _, terminal), (simulator, game)) in runs.iter().zip(simulator.iter().zip(&game)) {
        assert_eq!(simulator, terminal);
        assert_eq!(game, terminal);
    }
}

#[test]
fn should_write_assets_into_the_game_before_the_program_starts() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[
            (
                MAIN,
                "print(get_shell.host_computer.File(\"/root/greybel-assets/maps/e1m1.txt\").get_content)",
            ),
            ("file:///project/maps/e1m1.txt", "#..#\n#..#"),
        ]);
        let launch = harness.send_launch(&Launch {
            root: Some("file:///project".into()),
            environment: Environment::Game { port },
            assets: Some(AssetSettings {
                files: vec!["maps/*.txt".to_owned()],
                exclude: Vec::new(),
                ingame_folder: "/root/greybel-assets".to_owned(),
                bundle_module: None,
            }),
            ..create_mock_launch(false, false)
        });
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(*harness.terminal.print_log.borrow(), ["#..#\n#..#"]);
    });
}

#[test]
fn should_deploy_only_asset_changes_as_the_simulator_does() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/greybel-asset-record-{}", std::process::id());
        let mut harness = create_asset_harness(&folder);
        let mut reports = Vec::new();

        for run in ASSET_RUNS {
            let launch = harness.send_launch(&create_asset_launch(
                &folder,
                run,
                Environment::Game { port },
            ));
            let exit = harness.wait_on_io(launch, RUN_TIME).await;

            assert_eq!(exit, Ok(Exit::Completion));
            reports.push((
                find_asset_summary(&harness),
                harness.terminal.print_log.borrow().last().cloned(),
            ));
        }

        let reference: Vec<_> = ASSET_RUNS
            .iter()
            .map(|run| (Some(run.summary.to_owned()), Some(run.types.to_owned())))
            .collect();

        assert_eq!(reports, reference);
    });
}

#[test]
#[ignore = "real-game stress run"]
fn should_deploy_assets_on_every_run_of_a_series() {
    let count: usize = std::env::var("GREYBEL_ASSET_RUN_COUNT").map_or(100, |count| {
        count.parse().expect("GREYBEL_ASSET_RUN_COUNT is a number")
    });

    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/greybel-asset-series-{}", std::process::id());
        let mut harness = create_asset_harness(&folder);
        let mut failures = Vec::new();

        for index in 0..count {
            let run = &ASSET_RUNS[index % ASSET_RUNS.len()];
            let launch = harness.send_launch(&create_asset_launch(
                &folder,
                run,
                Environment::Game { port },
            ));
            let exit = harness.wait_on_io(launch, RUN_TIME).await;

            if exit != Ok(Exit::Completion) {
                println!("ASSET_RUN_FAILURE {index}: {exit:?}");
                failures.push(index);
            }
        }

        println!("ASSET_RUNS {count} failures {}", failures.len());
        assert_eq!(failures, Vec::<usize>::new());
    });
}

#[test]
fn should_run_the_files_a_program_imports_from_the_editor() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let main = "import_code(\"/lib.src\")\nprint(double(4))";
        let library = "double = function(n)\n  return n * 2\nend function";
        let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);

        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(*harness.terminal.print_log.borrow(), ["8"]);
    });
}

#[test]
fn should_stop_at_a_breakpoint_in_the_game_step_and_continue() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, "a = 1\nb = a + 1\nprint(b)\nprint(a)")]);

        set_breakpoints_on_io(&mut harness, vec![create_breakpoint(2)]).await;

        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;

        let frames = harness
            .request_on_io(&StackTrace {})
            .await
            .expect("a stack");
        let scopes = harness
            .request_on_io(&Scopes { frame: 0 })
            .await
            .expect("scopes");
        let variables = request_variables_on_io(&mut harness, scopes[0].reference).await;

        harness.step(StepMode::Over);
        harness.stops_on_io(2, RUN_TIME).await;
        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;

        assert_eq!(
            *harness.stops.borrow(),
            [
                create_stop(StopReason::Breakpoint, 2),
                create_stop(StopReason::Step, 3)
            ]
        );

        let location = frames[0].location.as_ref().expect("a location");

        assert_eq!((location.uri.as_str(), location.line), (MAIN, 2));
        assert!(
            variables
                .iter()
                .any(|variable| variable.name == "a" && variable.value == "1"),
            "{variables:?}"
        );
        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(harness.terminal.print_log.borrow().join("\n"), "2\n1");
    });
}

#[test]
fn should_stop_on_debugger_statements_in_the_game_and_a_final_one() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, "x = 41\ndebugger\nprint(x)\ndebugger")]);
        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;
        harness.editor.send(&Continue {}).expect("sent");
        harness.stops_on_io(2, RUN_TIME).await;
        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;
        let lines: Vec<Option<u32>> = harness
            .stops
            .borrow()
            .iter()
            .map(|stop| stop.line)
            .collect();

        assert_eq!(lines, [Some(2), Some(4)]);
        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(harness.terminal.print_log.borrow().join("\n"), "41");
    });
}

#[test]
fn should_evaluate_code_at_debugger_statements_in_the_game_until_the_program_continues() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, "x = 41\ndebugger\nprint(x)\ndebugger")]);
        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;

        let middle_value = harness
            .request_on_io(&Evaluate { code: "x".into() })
            .await
            .expect("evaluated")
            .expect("a value")
            .value;

        harness.editor.send(&Continue {}).expect("sent");
        harness.stops_on_io(2, RUN_TIME).await;

        let assignment = harness
            .request_on_io(&Evaluate {
                code: "y = x + 1".into(),
            })
            .await
            .expect("evaluated");
        let final_value = harness
            .request_on_io(&Evaluate { code: "y".into() })
            .await
            .expect("evaluated")
            .expect("a value")
            .value;

        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;

        assert_eq!(
            (
                middle_value.as_str(),
                assignment.is_none(),
                final_value.as_str()
            ),
            ("41", true, "42")
        );
        assert_eq!(harness.stops.borrow().len(), 2);
        assert_eq!(exit, Ok(Exit::Completion));
    });
}

#[test]
fn should_step_into_and_out_of_calls_in_the_game_and_show_every_frames_variables() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "f = function(x)\n  y = x * 2\n  return y\nend function\nnested = [[[[[1]]]]]\na = f(1)\nprint(a)";
        let mut harness = Harness::new(&[(MAIN, source)]);

        set_breakpoints_on_io(&mut harness, vec![create_breakpoint(6)]).await;

        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;

        harness.step(StepMode::Into);
        harness.stops_on_io(2, RUN_TIME).await;

        let frames = harness
            .request_on_io(&StackTrace {})
            .await
            .expect("a stack");
        let outer = harness
            .request_on_io(&Scopes { frame: 1 })
            .await
            .expect("scopes");
        let outer_globals = request_variables_on_io(&mut harness, outer[1].reference).await;
        let mut nested = find_variable(&outer_globals, "nested").clone();
        let mut depth = 0;

        while nested.reference != 0 {
            nested = request_variables_on_io(&mut harness, nested.reference)
                .await
                .remove(0);
            depth += 1;
        }

        harness.step(StepMode::Out);
        harness.stops_on_io(3, RUN_TIME).await;
        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;

        assert_eq!(harness.stop_lines(), [Some(6), Some(2), Some(7)]);

        let names: Vec<&str> = frames.iter().map(|frame| frame.name.as_str()).collect();

        assert_eq!(names, ["function main.src:2", "main.src"]);
        assert_eq!((depth, nested.value.as_str()), (5, "1"));
        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(*harness.terminal.print_log.borrow(), ["2"]);
    });
}

#[test]
fn should_evaluate_and_set_variables_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "data = {\"name\": \"neo\"}\nx = 1\nprint(x)\nprint(data.name)";
        let mut harness = Harness::new(&[(MAIN, source)]);

        set_breakpoints_on_io(&mut harness, vec![create_breakpoint(3)]).await;

        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;

        let scopes = harness
            .request_on_io(&Scopes { frame: 0 })
            .await
            .expect("scopes");
        let globals = request_variables_on_io(&mut harness, scopes[1].reference).await;
        let data = find_variable(&globals, "data").clone();

        let list = harness
            .request_on_io(&Evaluate {
                code: "[x, x + 1]".into(),
            })
            .await
            .expect("evaluated")
            .expect("a value");
        let items = request_variables_on_io(&mut harness, list.reference).await;
        let invalid = harness
            .request_on_io(&Evaluate { code: "1 +".into() })
            .await;
        let x = harness
            .request_on_io(&SetVariable {
                reference: scopes[0].reference,
                name: "x".into(),
                value: "20 + 1".into(),
            })
            .await
            .expect("set");
        let name = harness
            .request_on_io(&SetVariable {
                reference: data.reference,
                name: "name".into(),
                value: "\"trinity\"".into(),
            })
            .await
            .expect("set");

        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;

        assert_eq!(
            (list.value.as_str(), list.type_name.as_str()),
            ("[1, 2]", "list")
        );

        let items: Vec<&str> = items.iter().map(|item| item.value.as_str()).collect();

        assert_eq!(items, ["1", "2"]);
        assert!(invalid.is_err(), "{invalid:?}");
        assert_eq!(
            (x.value.as_str(), name.value.as_str()),
            ("21", "\"trinity\"")
        );
        assert_eq!(harness.stops.borrow().len(), 1);
        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(
            harness.terminal.print_log.borrow().join("\n"),
            "21\ntrinity"
        );
    });
}

#[test]
fn should_stop_by_conditions_hit_counts_and_log_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "total = 0\nfor i in range(1, 5)\n  total = total + i\n  wait(0.01)\nend for\nprint(total)";
        let mut harness = Harness::new(&[(MAIN, source)]);

        set_breakpoints_on_io(
            &mut harness,
            vec![
                SourceBreakpoint {
                    condition: Some("i % 2 == 0".to_owned()),
                    hit_condition: Some("2".to_owned()),
                    ..create_breakpoint(3)
                },
                SourceBreakpoint {
                    log_message: Some("i is {i}".to_owned()),
                    ..create_breakpoint(4)
                },
            ],
        )
        .await;

        let mut launch = Box::pin(harness.launch_in_game(port, true));

        harness.stops_on_io(1, RUN_TIME).await;

        let at_stop = harness
            .request_on_io(&Evaluate { code: "i".into() })
            .await
            .expect("evaluated")
            .expect("a value");

        set_breakpoints_on_io(&mut harness, vec![create_breakpoint(6)]).await;
        harness.editor.send(&Continue {}).expect("sent");
        harness.stops_on_io(2, RUN_TIME).await;
        harness.editor.send(&Continue {}).expect("sent");

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;

        assert_eq!(at_stop.value, "4");
        assert_eq!(harness.stop_lines(), [Some(3), Some(6)]);

        let logs: Vec<String> = harness
            .logs
            .borrow()
            .iter()
            .map(|log| log.text.clone())
            .collect();

        assert_eq!(logs, ["i is 1", "i is 2", "i is 3"]);
        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(*harness.terminal.print_log.borrow(), ["15"]);
    });
}

#[test]
fn should_name_the_files_of_a_program_that_launches_itself_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let main = "#include \"/inc.src\"\n#import m from \"/mod.src\"\nimport_code(\"/lib.src\")\nwhat = \"\"\nif params.len > 0 then what = params[0]\nif what == \"\" then\n  for name in [\"inc\", \"mod\", \"lib\", \"main\"]\n    print name + \"=\" + get_shell.launch(program_path, name)\n  end for\nend if\nif what == \"inc\" then crash_inc\nif what == \"mod\" then m.crash\nif what == \"lib\" then crash_lib\nif what == \"main\" then x = [1][8]";
        let mut harness = Harness::new(&[
            (MAIN, main),
            (
                "file:///project/inc.src",
                "crash_inc = function\n  return [1][5]\nend function",
            ),
            (
                "file:///project/mod.src",
                "module.exports = {}\nmodule.exports.crash = function\n  return [1][6]\nend function",
            ),
            (
                LIBRARY,
                "crash_lib = function\n\n  return [1][7]\nend function",
            ),
        ]);

        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let crash = |index: u32, at: &str, stack: &[&str]| {
            let mut lines = vec![format!(
                "<color=red>Runtime Error: Index Error: list index ({index}) out of range (-1 to 0) [{at}]</color>"
            )];

            lines.extend(
                stack
                    .iter()
                    .map(|frame| format!("<color=red>  {frame}</color>")),
            );

            lines.join("\n")
        };
        let reference_output = [
            crash(
                5,
                "/project/inc.src line 2",
                &["/project/inc.src:2", "/project/main.src:11"],
            ),
            "inc=1".to_owned(),
            crash(
                6,
                "/project/mod.src line 3",
                &["/project/mod.src:3", "/project/main.src:12"],
            ),
            "mod=1".to_owned(),
            crash(
                7,
                "/project/lib.src line 3",
                &["/project/lib.src:3", "/project/main.src:13"],
            ),
            "lib=1".to_owned(),
            crash(8, "/project/main.src line 14", &["/project/main.src:14"]),
            "main=1".to_owned(),
        ];

        assert_eq!(
            harness.terminal.print_log.borrow().join("\n"),
            reference_output.join("\n")
        );
    });
}

#[test]
fn should_stop_in_the_files_a_program_includes_and_imports_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let main = "#include \"/inc.src\"\nimport_code(\"/lib.src\")\nprint(triple(2) + double(4))";
        let included_source = "triple = function(n)\n  return n * 3\nend function";
        let library = "double = function(n)\n  return n * 2\nend function";
        let mut harness = Harness::new(&[
            (MAIN, main),
            ("file:///project/inc.src", included_source),
            (LIBRARY, library),
        ]);

        for (uri, line) in [("file:///project/inc.src", 2), (LIBRARY, 2)] {
            harness
                .request_on_io(&create_breakpoints_request(
                    uri,
                    vec![create_breakpoint(line)],
                ))
                .await
                .expect("set");
        }

        let mut launch = Box::pin(harness.launch_in_game(port, true));
        let mut locations = Vec::new();

        for stops in 1..=2 {
            harness.stops_on_io(stops, RUN_TIME).await;

            let frames = harness
                .request_on_io(&StackTrace {})
                .await
                .expect("a stack");
            let location = frames[0].location.clone().expect("a location");

            locations.push((location.uri, location.line));
            harness.editor.send(&Continue {}).expect("sent");
        }

        let exit = harness.wait_on_io(launch.as_mut(), RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(
            locations,
            [
                ("file:///project/inc.src".to_owned(), 2),
                (LIBRARY.to_owned(), 2)
            ]
        );
        assert_eq!(*harness.terminal.print_log.borrow(), ["14"]);
    });
}

#[test]
fn should_profile_functions_of_imports_at_their_source_lines_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let main = "A = 1\nB = 2\nC = 3\nD = 4\nE = 5\nimport_code(\"/lib.src\")\nfor i in range(1, 20)\n  double(i)\nend for";
        let library = "// helpers\n\ndouble = function(n)\n  return n * 2\nend function";
        let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);

        let launch = harness.launch_in_game_with_profile(port);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let profile = profiles.first().expect("a profile");
        let double = profile
            .functions
            .iter()
            .find(|function| function.name == "double")
            .unwrap_or_else(|| panic!("no profile for double: {:?}", profile.functions));

        assert_eq!(double.calls, 20);
        assert_eq!(
            double
                .location
                .as_ref()
                .map(|location| (&*location.uri, location.line)),
            Some((LIBRARY, 4))
        );
    });
}

#[test]
fn should_profile_functions_of_greybel_library_modules_by_name_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let main =
            "#import greybel from \"greybel:util\"\nfor i in range(1, 5)\n  greybel.flush\nend for";
        let mut harness = Harness::new(&[(MAIN, main)]);

        let launch = harness.launch_in_game_with_profile(port);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let profile = profiles.first().expect("a profile");
        let flush = profile
            .functions
            .iter()
            .find(|function| function.name == "flush")
            .unwrap_or_else(|| panic!("no profile for flush: {:?}", profile.functions));

        assert_eq!(flush.calls, 5);
        assert_eq!(
            flush.location.as_ref().map(|location| &*location.uri),
            Some("greybel:util")
        );
    });
}

#[test]
fn should_profile_source_lines_in_the_game_without_waits() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "total = 0\nfor i in range(1, 2000)\n  total = total + i\nend for\nwait(0.2)\nprint(total)";
        let mut harness = Harness::new(&[(MAIN, source)]);

        let launch = harness.launch_in_game_with_line_profile(port);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let lines = profiles
            .first()
            .and_then(|profile| profile.lines.as_ref())
            .expect("a line profile");
        let line = |number: u32| {
            lines
                .iter()
                .find(|line| &*line.uri == MAIN && line.line == number)
                .unwrap_or_else(|| panic!("no line {number}: {lines:?}"))
        };

        assert!(line(3).hits >= 2000, "{lines:?}");
        assert!(line(5).self_microseconds < 150_000, "{lines:?}");
        assert!(line(3).self_microseconds > 0, "{lines:?}");
    });
}

#[test]
fn should_report_work_per_update_without_waits_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "for frame in range(1, 4)\n  print(frame)\n  wait(0.25)\nend for";
        let mut harness = Harness::new(&[(MAIN, source)]);

        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let work: Vec<u64> = harness
            .terminal
            .work
            .borrow()
            .iter()
            .flatten()
            .copied()
            .collect();

        assert!(!work.is_empty(), "{work:?}");
        assert!(work.iter().sum::<u64>() < 50_000, "{work:?}");
    });
}

#[test]
fn should_profile_functions_recursion_and_waits_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "recurse = function(n)\n  if n > 0 then recurse(n - 1)\nend function\nwaiter = function\n  for i in range(1, 2)\n    wait(0.02)\n  end for\nend function\nrecurse(3)\nwaiter";
        let mut harness = Harness::new(&[(MAIN, source)]);

        let launch = harness.launch_in_game_with_profile(port);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let profile = profiles.first().expect("a profile");
        let function = |name: &str| {
            profile
                .functions
                .iter()
                .find(|function| function.name == name)
                .unwrap_or_else(|| panic!("no profile for {name}: {:?}", profile.functions))
        };
        let recursion = function("recurse");
        let waiter = function("waiter");
        let wait = function("native wait");

        assert_eq!(recursion.calls, 4);
        assert_eq!(
            recursion
                .location
                .as_ref()
                .map(|location| (&*location.uri, location.line)),
            Some((MAIN, 2))
        );
        assert!(recursion.total_microseconds >= recursion.self_microseconds);
        assert_eq!(waiter.calls, 1);
        assert_eq!(
            waiter
                .location
                .as_ref()
                .map(|location| (&*location.uri, location.line)),
            Some((MAIN, 5))
        );
        assert!(waiter.wait_microseconds > 0, "{:?}", profile.functions);
        assert_eq!(wait.calls, 2);
        assert!(wait.wait_microseconds > 0);
        assert!(wait.total_microseconds >= wait.wait_microseconds);
        assert!(
            harness
                .logs
                .borrow()
                .iter()
                .any(|log| log.text.contains("self time excludes"))
        );
    });
}

#[test]
fn should_respond_once_to_the_terminal_extension_hello_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(
            MAIN,
            "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)\nwait(0.3)\nprint(\"next [\" + poll_input + \"]\")",
        )]);

        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion));
        assert!(output.contains("available 1"), "{output:?}");
        assert!(output.contains("next []"), "{output:?}");
    });
}
