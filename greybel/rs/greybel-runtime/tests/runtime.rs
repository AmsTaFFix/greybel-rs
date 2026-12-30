use std::cell::Cell;
use std::fmt::Write;
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;

use duplex_transport::Error;
use greybel_bundler::AssetBundle;
use greybel_documents::Uri;
use greybel_runtime::Yielder;

use crate::support::asset_deploy::{
    ASSET_RUNS, create_asset_harness, create_asset_launch, create_root_environment,
    find_asset_summary,
};
use crate::support::editor::{
    AssetSettings, Continue, Environment, Evaluate, EvaluationFailure, Exit, InspectionFailure,
    Launch, LaunchFailure, Pause, Scopes, SetVariable, StackTrace, StepMode, StopReason, Terminate,
    Variables,
};
use crate::support::runtime::{
    LOOP, LaunchFuture, PROGRAM, collect_values_at_stops, create_breakpoint,
    create_conditional_breakpoint, create_log, create_stop, set_breakpoints,
    set_source_breakpoints,
};
use crate::support::{Harness, LIBRARY, MAIN, create_mock_launch, find_variable};

#[test]
fn should_run_a_program_to_its_end() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["2\n3"]);
}

#[test]
fn should_run_a_program_larger_than_the_default_message_limit() {
    let filler = (0..8_000).fold(String::new(), |mut filler, index| {
        let _ = writeln!(filler, "x{index} = {index}");

        filler
    });
    let program = format!("{filler}print \"done\"");

    assert!(program.len() > 64 << 10);

    let mut harness = Harness::new(&[(MAIN, program.as_str())]);

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["done"]);
}

#[test]
fn should_deliver_the_last_output_before_the_exit() {
    let mut harness =
        Harness::with_eager_world(&[(MAIN, "print(\"界\" * 160000)\nprint(\"done\")")]);

    let launch = harness.launch(false, false);
    let exit = harness.wait_by_task(launch);

    assert_eq!(exit, Ok(Exit::Completion));

    let prints = harness.terminal.print_log.borrow();

    assert!(
        prints.last().is_some_and(|text| text.ends_with("done")),
        "{} prints",
        prints.len()
    );
}

#[test]
fn should_deliver_the_output_before_a_stop() {
    let mut harness =
        Harness::with_eager_world(&[(MAIN, "print(\"界\" * 160000)\nprint(\"done\")")]);

    set_breakpoints(&mut harness, MAIN, &[2]);

    let launch = harness.launch(true, false);
    let mut launch = pin!(launch);

    harness.await_stops_by_task(1);

    assert_eq!(harness.last_stop(), create_stop(StopReason::Breakpoint, 2));
    assert_eq!(
        harness.terminal.print_log.borrow().concat().chars().count(),
        160_000
    );

    harness.editor.send(&Continue {}).expect("sent");

    assert_eq!(harness.wait_by_task(launch.as_mut()), Ok(Exit::Completion));
}

#[test]
fn should_report_a_runtime_error_with_its_stack() {
    let mut harness = Harness::new(&[(
        MAIN,
        "f = function\n  return 1 / undefined_name\nend function\nf",
    )]);

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch).expect("launched");

    let Exit::Crash { message, stack } = exit else {
        panic!("expected a failure, got {exit:?}");
    };

    assert!(message.contains("undefined_name"), "{message}");

    let lines: Vec<u32> = stack.iter().map(|location| location.line).collect();

    assert_eq!(lines, [2, 4]);
    assert_eq!(
        *harness.terminal.print_log.borrow(),
        [
            "<color=red>Runtime Error: Undefined Identifier: 'undefined_name' is unknown in this context [/project/main.src line 2]</color>\n<color=red>  /project/main.src:2</color>\n<color=red>  /project/main.src:4</color>"
        ]
    );
}

#[test]
fn should_refuse_a_program_with_a_syntax_error() {
    let mut harness = Harness::new(&[(MAIN, "if true then\nprint(1")]);

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    let Err(Error::Failure(LaunchFailure::Invalid {
        location: Some(location),
        ..
    })) = exit
    else {
        panic!("expected a syntax error with its place, got {exit:?}");
    };

    assert_eq!((location.uri.as_str(), location.line), (MAIN, 2));
}

#[cfg(not(feature = "game"))]
#[test]
fn should_refuse_to_run_in_the_game_here() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    let launch = harness.launch_in_game(7777, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Err(Error::Failure(LaunchFailure::Unavailable)));
}

#[test]
fn should_stop_at_a_breakpoint_and_continue() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_breakpoints(&mut harness, MAIN, &[7]);

    let launch = harness.launch(true, false);
    let mut launch = pin!(launch);

    harness.await_stops(1);

    let printed_at_stop = harness.terminal.print_log.borrow().clone();

    harness.editor.send(&Continue {}).expect("sent");

    let exit = harness.wait(launch.as_mut());

    assert_eq!(harness.last_stop(), create_stop(StopReason::Breakpoint, 7));
    assert!(printed_at_stop.is_empty());
    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["2\n3"]);
}

#[test]
fn should_ignore_breakpoints_without_debugging() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_breakpoints(&mut harness, MAIN, &[7]);

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert!(harness.stops.borrow().is_empty());
}

#[test]
fn should_stop_on_entry() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);
    let _launch = pin!(harness.launch(true, true));

    harness.await_stops(1);

    assert_eq!(harness.last_stop(), create_stop(StopReason::Entry, 1));
}

#[test]
fn should_step_over_into_and_out_of_calls() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_breakpoints(&mut harness, MAIN, &[5]);

    let _launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    harness.step(StepMode::Over);
    harness.await_stops(2);
    harness.step(StepMode::Into);
    harness.await_stops(3);
    harness.step(StepMode::Out);
    harness.await_stops(4);

    assert_eq!(
        *harness.stops.borrow(),
        [
            create_stop(StopReason::Breakpoint, 5),
            create_stop(StopReason::Step, 6),
            create_stop(StopReason::Step, 2),
            create_stop(StopReason::Step, 7),
        ]
    );
}

#[test]
fn should_show_the_stack_and_its_variables() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_breakpoints(&mut harness, MAIN, &[3]);

    let _launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    let frames = harness.request(&StackTrace {}).expect("a stack");
    let scopes = harness
        .request(&Scopes {
            frame: frames[0].id,
        })
        .expect("scopes");
    let locals = harness
        .request(&Variables {
            reference: scopes[0].reference,
        })
        .expect("locals");

    let frame_locations: Vec<(&str, Option<u32>)> = frames
        .iter()
        .map(|frame| {
            (
                frame.name.as_str(),
                frame.location.as_ref().map(|location| location.line),
            )
        })
        .collect();

    assert_eq!(frame_locations, [("f", Some(3)), ("main.src", Some(6))]);

    let scopes: Vec<&str> = scopes.iter().map(|scope| scope.name.as_str()).collect();

    assert_eq!(scopes, ["Locals", "Globals"]);

    let locals: Vec<(&str, &str, &str)> = locals
        .iter()
        .map(|variable| {
            (
                variable.name.as_str(),
                variable.value.as_str(),
                variable.type_name.as_str(),
            )
        })
        .collect();

    assert_eq!(locals, [("x", "1", "number"), ("y", "2", "number")]);
}

#[test]
fn should_expand_lists_and_maps() {
    let mut harness = Harness::new(&[(
        MAIN,
        "data = {\"name\": \"neo\", \"items\": [1, 2]}\nprint(data.name)",
    )]);

    set_breakpoints(&mut harness, MAIN, &[2]);

    let _launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    let globals = harness.request_globals(0);
    let data = find_variable(&globals, "data");

    let entries = harness
        .request(&Variables {
            reference: data.reference,
        })
        .expect("entries");
    let items = harness
        .request(&Variables {
            reference: find_variable(&entries, "items").reference,
        })
        .expect("items");

    assert_eq!(data.type_name, "map");
    assert_ne!(data.reference, 0);

    let entries: Vec<(&str, &str)> = entries
        .iter()
        .map(|variable| (variable.name.as_str(), variable.value.as_str()))
        .collect();

    assert_eq!(entries, [("name", "\"neo\""), ("items", "[1, 2]")]);

    let items: Vec<(&str, &str)> = items
        .iter()
        .map(|variable| (variable.name.as_str(), variable.value.as_str()))
        .collect();

    assert_eq!(items, [("0", "1"), ("1", "2")]);
}

#[test]
fn should_evaluate_expressions_and_statements_where_it_stopped() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_breakpoints(&mut harness, MAIN, &[3]);

    let mut launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    let value = harness.request(&Evaluate {
        code: "y + 40".into(),
    });
    let assignment_result = harness.request(&Evaluate {
        code: "y = 10".into(),
    });
    let failure_result = harness.request(&Evaluate { code: "1 +".into() });

    harness.editor.send(&Continue {}).expect("sent");

    let exit = harness.wait(launch.as_mut());

    let value = value.expect("evaluated").expect("a value");

    assert_eq!(
        (
            value.value.as_str(),
            value.type_name.as_str(),
            value.reference
        ),
        ("42", "number", 0)
    );
    assert_eq!(assignment_result, Ok(None));
    assert!(
        matches!(
            failure_result,
            Err(Error::Failure(EvaluationFailure::CodeError { .. }))
        ),
        "{failure_result:?}"
    );
    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["10\n11"]);
}

#[test]
fn should_refuse_to_inspect_a_running_program() {
    let mut harness = Harness::new(&[(MAIN, "while true\nend while")]);
    let _launch = pin!(harness.launch(true, false));

    harness.run_for(20);

    let frames = harness.request(&StackTrace {});

    assert_eq!(
        frames,
        Err(Error::Failure(InspectionFailure::ActiveProgram))
    );
}

#[test]
fn should_pause_a_running_program() {
    let mut harness = Harness::new(&[(MAIN, "i = 0\nwhile true\n  i = i + 1\nend while")]);
    let _launch = pin!(harness.launch(true, false));

    harness.run_for(20);

    harness.editor.send(&Pause {}).expect("sent");
    harness.await_stops(1);

    let stop = harness.last_stop();

    assert_eq!(stop.reason, StopReason::Pause);
    assert!(matches!(stop.line, Some(2..=3)), "{stop:?}");
}

#[test]
fn should_pause_and_resume_without_debug_statement_compilation() {
    let mut harness = Harness::new(&[(MAIN, "i = 0\nwhile true\n  i = i + 1\nend while")]);
    let launch = Launch {
        pausable: Some(true),
        ..create_mock_launch(false, false)
    };
    let _launch = pin!(harness.send_launch(&launch));

    harness.run_for(20);

    harness.editor.send(&Pause {}).expect("sent");
    harness.await_stops(1);

    let stop = harness.last_stop();

    assert_eq!(stop.reason, StopReason::Pause);
    assert!(matches!(stop.line, Some(2..=3)), "{stop:?}");

    harness.editor.send(&Continue {}).expect("sent");
    harness.run_for(20);

    assert_eq!(harness.stops.borrow().len(), 1);
}

#[test]
fn should_pause_a_program_paused_before_it_started() {
    let mut harness = Harness::new(&[(MAIN, "i = 0\nwhile true\n  i = i + 1\nend while")]);
    let _launch = pin!(harness.launch(true, false));

    harness.editor.send(&Pause {}).expect("sent");
    harness.await_stops(1);

    assert_eq!(harness.last_stop(), create_stop(StopReason::Pause, 1));
}

#[test]
fn should_ignore_a_pause_while_no_program_runs() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    harness.editor.send(&Pause {}).expect("sent");
    harness.run_for(20);

    let launch = harness.launch(true, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(harness.stop_lines(), []);
}

#[test]
fn should_wait_on_its_host_when_a_running_program_yields() {
    let yields = Rc::new(Cell::new(0));
    let yield_counter = Rc::clone(&yields);
    let yielder: Yielder = Rc::new(move || {
        yield_counter.set(yield_counter.get() + 1);

        let mut has_waited = false;

        Box::pin(std::future::poll_fn(move |context| {
            if has_waited {
                return Poll::Ready(());
            }

            has_waited = true;
            context.waker().wake_by_ref();

            Poll::Pending
        }))
    });
    let mut harness = Harness::with_runtime(
        &[(MAIN, "i = 0\nwhile true\n  i = i + 1\nend while")],
        |runtime| runtime.with_yielder(yielder),
    );
    let _launch = pin!(harness.launch(true, false));

    harness.run_for(50);

    harness.editor.send(&Pause {}).expect("sent");
    harness.await_stops(1);

    assert!(yields.get() > 0);
    assert_eq!(harness.last_stop().reason, StopReason::Pause);
}

#[test]
fn should_terminate_a_running_program() {
    let mut harness = Harness::new(&[(MAIN, "while true\nend while")]);
    let mut launch = pin!(harness.launch(false, false));

    harness.run_for(20);

    harness.editor.send(&Terminate {}).expect("sent");

    let exit = harness.wait(launch.as_mut());

    assert_eq!(exit, Ok(Exit::Termination));
}

#[test]
fn should_terminate_a_stopped_program() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);
    let mut launch = pin!(harness.launch(true, true));

    harness.await_stops(1);

    harness.editor.send(&Terminate {}).expect("sent");

    let exit = harness.wait(launch.as_mut());

    assert_eq!(exit, Ok(Exit::Termination));
    assert!(harness.terminal.print_log.borrow().is_empty());
}

#[test]
fn should_stop_in_a_file_the_program_imports() {
    let main = "import_code(\"/lib.src\")\nprint(double(4))";
    let library = "double = function(n)\n  return n * 2\nend function";
    let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);

    set_breakpoints(&mut harness, LIBRARY, &[2]);

    let mut launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    let frames = harness.request(&StackTrace {}).expect("a stack");

    harness.editor.send(&Continue {}).expect("sent");

    let exit = harness.wait(launch.as_mut());

    let location = frames[0].location.as_ref().expect("a location");

    assert_eq!((location.uri.as_str(), location.line), (LIBRARY, 2));
    assert_eq!(frames[0].name, "double");
    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["8"]);
}

#[test]
fn should_resolve_an_import_with_the_extensions_of_the_launch() {
    let library = "file:///project/lib.gs";
    let files = [
        (MAIN, "import_code(\"/lib\")\nprint(x)"),
        (library, "x = 1"),
    ];
    let mut resolving_harness = Harness::new(&files);
    let mut non_resolving_harness = Harness::new(&files);

    let resolved_exit = resolving_harness.send_launch(&create_mock_launch(false, false));
    let resolved_exit = resolving_harness.wait(resolved_exit);
    let unresolved_exit = non_resolving_harness.send_launch(&Launch {
        extensions: vec!["src".to_owned()].into(),
        ..create_mock_launch(false, false)
    });
    let unresolved_exit = non_resolving_harness.wait(unresolved_exit);

    assert_eq!(resolved_exit, Ok(Exit::Completion));
    assert_eq!(*resolving_harness.terminal.print_log.borrow(), ["1"]);
    assert!(
        matches!(
            unresolved_exit,
            Err(Error::Failure(LaunchFailure::Invalid { .. }))
        ),
        "{unresolved_exit:?}"
    );
}

#[test]
fn should_parse_in_strict_mode_when_the_launch_asks_for_it() {
    let files = [(MAIN, "x = 1\nx += 1\nprint(x)")];
    let mut tolerant = Harness::new(&files);
    let mut strict = Harness::new(&files);

    let tolerated_exit = tolerant.send_launch(&create_mock_launch(false, false));
    let tolerated_exit = tolerant.wait(tolerated_exit);
    let rejected_exit = strict.send_launch(&Launch {
        strict_mode: true,
        ..create_mock_launch(false, false)
    });
    let rejected_exit = strict.wait(rejected_exit);

    assert_eq!(tolerated_exit, Ok(Exit::Completion));
    assert!(
        matches!(
            rejected_exit,
            Err(Error::Failure(LaunchFailure::Invalid { .. }))
        ),
        "{rejected_exit:?}"
    );
}

#[test]
fn should_generate_the_mock_world_from_the_launchs_seed() {
    let program = "print(get_router.bssid_name)";
    let bssids = ["first", "first", "second"].map(|seed| {
        let mut harness = Harness::new(&[(MAIN, program)]);
        let launch = harness.send_launch(&Launch {
            environment: Environment::Mock {
                seed: seed.into(),
                memory_limit: 1024,
                user: None,
            },
            ..create_mock_launch(false, false)
        });

        assert_eq!(harness.wait(launch), Ok(Exit::Completion));

        harness.terminal.print_log.borrow().clone()
    });

    assert_eq!(bssids[0], bssids[1], "the same seed makes the same world");
    assert_ne!(bssids[0], bssids[2], "another seed makes another world");
}

#[test]
fn should_read_environment_variables_the_editor_gives() {
    let mut harness = Harness::new(&[(MAIN, "print(#envar NAME)")]);

    let launch = harness.launch_with_variables(false, false, &[("NAME", "neo")]);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["neo"]);
}

#[test]
fn should_write_assets_into_the_simulator_before_the_program_starts() {
    let mut harness = Harness::new(&[
        (
            MAIN,
            "print(get_shell.host_computer.File(\"/home/assets/maps/e1m1.txt\").get_content)",
        ),
        ("file:///project/maps/e1m1.txt", "#..#\n#..#"),
        ("file:///project/maps/draft.txt", "unused"),
    ]);
    let launch = harness.send_launch(&Launch {
        root: Some("file:///project".into()),
        assets: Some(AssetSettings {
            files: vec!["maps/*.txt".to_owned()],
            exclude: vec!["maps/draft.txt".to_owned()],
            ingame_folder: "/home/assets".to_owned(),
            bundle_module: None,
        }),
        ..create_mock_launch(false, false)
    });
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["#..#\n#..#"]);
}

#[test]
fn should_read_bundled_assets_through_the_generated_module_in_the_simulator() {
    let mut harness = Harness::new(&[
        (
            MAIN,
            "#import assets from \"bundle.src\"\n\
             print(assets.read(\"maps/e1m2.txt\") + assets.read(\"maps/e1m1.txt\"))\n\
             print(typeof(get_shell.host_computer.File(\"/home/assets/maps/e1m1.txt\")))",
        ),
        ("file:///project/maps/e1m1.txt", "#..#"),
        ("file:///project/maps/e1m2.txt", "\u{4000}|"),
    ]);
    let launch = harness.send_launch(&Launch {
        root: Some("file:///project".into()),
        variables: [("ASSET_FOLDER".to_owned(), "/home/assets/".to_owned())]
            .into_iter()
            .collect(),
        assets: Some(AssetSettings {
            files: vec!["maps/*.txt".to_owned()],
            exclude: Vec::new(),
            ingame_folder: "/home/assets".to_owned(),
            bundle_module: Some("bundle.src".to_owned()),
        }),
        ..create_mock_launch(false, false)
    });
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(
        harness.terminal.print_log.borrow().join("\n"),
        "\u{4000}|#..#\nnull"
    );
}

#[test]
fn should_deploy_only_asset_changes_into_the_simulator() {
    let folder = "/root/greybel-asset-record";
    let mut harness = create_asset_harness(folder);
    let mut reports = Vec::new();

    for run in ASSET_RUNS {
        let launch =
            harness.send_launch(&create_asset_launch(folder, run, create_root_environment()));
        let exit = harness.wait(launch);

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
}

#[test]
fn should_keep_the_assets_of_another_project_in_the_same_folder() {
    let folder = "/root/shared-assets";
    let program = format!(
        "types = []\n\
         for name in [\"a\", \"b\", \"c\"]\n\
         \ttypes.push(typeof(get_shell.host_computer.File(\"{folder}/maps/\" + name + \".txt\")))\n\
         end for\n\
         print(types.join(\" \"))"
    );
    let mut harness = Harness::with_shared_world(&[
        (MAIN, program.as_str()),
        ("file:///project/maps/a.txt", "a"),
        ("file:///project/maps/b.txt", "b"),
        ("file:///other/maps/c.txt", "c"),
    ]);
    let runs: [(&str, &[&str]); 3] = [
        ("file:///project", &[]),
        ("file:///other", &[]),
        ("file:///project", &["maps/b.txt"]),
    ];
    let mut reports = Vec::new();

    for (root, exclude) in runs {
        let launch = harness.send_launch(&Launch {
            root: Some(root.into()),
            environment: create_root_environment(),
            assets: Some(AssetSettings {
                files: vec!["maps/*.txt".to_owned()],
                exclude: exclude.iter().map(|path| (*path).to_owned()).collect(),
                ingame_folder: folder.to_owned(),
                bundle_module: None,
            }),
            ..create_mock_launch(false, false)
        });
        let exit = harness.wait(launch);

        assert_eq!(exit, Ok(Exit::Completion));
        reports.push((
            find_asset_summary(&harness),
            harness.terminal.print_log.borrow().last().cloned(),
        ));
    }

    assert_eq!(
        reports,
        [
            (
                "Assets: 2 written, 0 unchanged, 0 deleted.",
                "file file null"
            ),
            (
                "Assets: 1 written, 0 unchanged, 0 deleted.",
                "file file file"
            ),
            (
                "Assets: 0 written, 1 unchanged, 1 deleted.",
                "file null file"
            ),
        ]
        .map(|(summary, types)| (Some(summary.to_owned()), Some(types.to_owned())))
    );
}

fn create_part_name(root: &str, number: usize) -> String {
    AssetBundle {
        ingame_folder: String::new(),
        project_key: AssetBundle::create_project_key(&Uri::parse(root).expect("a folder URI")),
        files: Vec::new(),
    }
    .part_name(number)
}

fn create_bundle_launch(
    entry: &str,
    root: &str,
    folder: &str,
    exclude: &[&str],
) -> Launch<'static> {
    Launch {
        entry: entry.to_owned().into(),
        root: Some(root.to_owned().into()),
        environment: create_root_environment(),
        variables: [("ASSET_FOLDER".to_owned(), format!("{folder}/"))]
            .into_iter()
            .collect(),
        assets: Some(AssetSettings {
            files: vec!["maps/*.txt".to_owned()],
            exclude: exclude.iter().map(|path| (*path).to_owned()).collect(),
            ingame_folder: folder.to_owned(),
            bundle_module: Some("bundle.src".to_owned()),
        }),
        ..create_mock_launch(false, false)
    }
}

#[test]
fn should_keep_the_bundle_parts_of_another_project_in_the_same_folder() {
    let folder = "/root/shared-bundle";
    let program = "#import assets from \"bundle.src\"\nprint(assets.read(\"maps/a.txt\"))";
    let other_program = format!(
        "#import assets from \"bundle.src\"\n\
         print(assets.read(\"maps/a.txt\"))\n\
         print(get_shell.host_computer.File(\"{folder}/{}\").get_content)",
        create_part_name("file:///project", 1)
    );
    let mut harness = Harness::with_shared_world(&[
        (MAIN, program),
        ("file:///project/maps/a.txt", "content of the project"),
        ("file:///other/main.src", other_program.as_str()),
        ("file:///other/maps/a.txt", "content of the other project"),
    ]);
    let mut outputs = Vec::new();

    for (entry, root) in [
        (MAIN, "file:///project"),
        ("file:///other/main.src", "file:///other"),
    ] {
        let launch = harness.send_launch(&create_bundle_launch(entry, root, folder, &[]));
        let exit = harness.wait(launch);

        assert_eq!(exit, Ok(Exit::Completion));
        outputs.push(harness.terminal.print_log.borrow().join("\n"));
        harness.terminal.print_log.borrow_mut().clear();
    }

    assert_eq!(
        outputs,
        [
            "content of the project",
            "content of the other project\ncontent of the project"
        ]
    );
}

#[test]
fn should_delete_the_obsolete_bundle_parts_of_a_project() {
    let folder = "/root/shrinking-bundle";
    let program = format!(
        "types = []\n\
         for number in [1, 2, 3]\n\
         \ttypes.push(typeof(get_shell.host_computer.File(\"{folder}/{}\" + number)))\n\
         end for\n\
         print(types.join(\" \"))",
        create_part_name("file:///project", 1).trim_end_matches('1')
    );
    let content = "x".repeat(100_000);
    let mut harness = Harness::with_shared_world(&[
        (MAIN, program.as_str()),
        ("file:///project/maps/a.txt", content.as_str()),
        ("file:///project/maps/b.txt", content.as_str()),
        ("file:///project/maps/c.txt", content.as_str()),
    ]);
    let mut reports = Vec::new();

    for exclude in [&[][..], &["maps/c.txt"]] {
        let launch = harness.send_launch(&create_bundle_launch(
            MAIN,
            "file:///project",
            folder,
            exclude,
        ));
        let exit = harness.wait(launch);

        assert_eq!(exit, Ok(Exit::Completion));
        reports.push((
            find_asset_summary(&harness),
            harness.terminal.print_log.borrow().last().cloned(),
        ));
    }

    assert_eq!(
        reports,
        [
            (
                "Assets: 3 written, 0 unchanged, 0 deleted.",
                "file file file"
            ),
            (
                "Assets: 0 written, 2 unchanged, 1 deleted.",
                "file file null"
            ),
        ]
        .map(|(summary, types)| (Some(summary.to_owned()), Some(types.to_owned())))
    );
}

#[test]
fn should_refuse_an_asset_pattern_without_a_match() {
    let mut harness = Harness::new(&[(MAIN, "print(1)")]);
    let launch = harness.send_launch(&Launch {
        root: Some("file:///project".into()),
        assets: Some(AssetSettings {
            files: vec!["maps/*.txt".to_owned()],
            exclude: Vec::new(),
            ingame_folder: "/root/assets".to_owned(),
            bundle_module: None,
        }),
        ..create_mock_launch(false, false)
    });
    let exit = harness.wait(launch);

    assert!(
        format!("{exit:?}").contains("The asset pattern `maps/*.txt` matches no file."),
        "{exit:?}"
    );
}

#[test]
fn should_read_the_programs_input_from_the_editor() {
    let mut harness = Harness::new(&[(
        MAIN,
        "name = user_input(\"name: \")\nprint(\"hello \" + name)",
    )]);

    harness
        .terminal
        .lines
        .borrow_mut()
        .push_back("neo".to_owned());

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(
        harness
            .terminal
            .print_log
            .borrow()
            .last()
            .map(String::as_str),
        Some("hello neo")
    );
}

#[test]
fn should_stop_only_where_a_breakpoints_condition_is_true() {
    let mut harness = Harness::new(&[(MAIN, LOOP)]);

    set_source_breakpoints(
        &mut harness,
        MAIN,
        vec![create_conditional_breakpoint(
            3,
            Some("i % 2 == 0"),
            None,
            None,
        )],
    );

    let mut launch: LaunchFuture = Box::pin(harness.launch(true, false));

    let values = collect_values_at_stops(&mut harness, &mut launch, "i");

    assert_eq!(values, ["2", "4"]);
    assert_eq!(*harness.terminal.print_log.borrow(), ["15"]);
}

#[test]
fn should_stop_by_a_breakpoints_hit_count() {
    let mut harness = Harness::new(&[(MAIN, LOOP)]);

    set_source_breakpoints(
        &mut harness,
        MAIN,
        vec![create_conditional_breakpoint(3, None, Some(">= 4"), None)],
    );

    let mut launch: LaunchFuture = Box::pin(harness.launch(true, false));

    let values = collect_values_at_stops(&mut harness, &mut launch, "i");

    assert_eq!(values, ["4", "5"]);
}

#[test]
fn should_refuse_a_hit_count_that_is_no_number() {
    let mut harness = Harness::new(&[(MAIN, LOOP)]);

    let set = set_source_breakpoints(
        &mut harness,
        MAIN,
        vec![create_conditional_breakpoint(3, None, Some("often"), None)],
    );

    assert!(!set[0].verified);
    assert!(
        set[0]
            .message
            .as_deref()
            .is_some_and(|message| message.contains("often")),
        "{set:?}"
    );
}

#[test]
fn should_resolve_breakpoints_against_program_bytecode() {
    let main = "import_code(\"/lib.src\")\nprint(\"first\")\n// comment\nprint(\"multi\" +\n  \"line\")\nprint(double(2))";
    let library = "double = function(n)\n\n  return n * 2\nend function";
    let other_file = "file:///project/unused.src";
    let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library), (other_file, "print(1)")]);

    let set = set_source_breakpoints(
        &mut harness,
        MAIN,
        [3, 5, 99, 0].into_iter().map(create_breakpoint).collect(),
    );

    set_breakpoints(&mut harness, LIBRARY, &[2]);
    set_breakpoints(&mut harness, other_file, &[1]);

    let mut launch = pin!(harness.launch(true, false));

    for count in 1..=3 {
        harness.await_stops(count);
        harness.editor.send(&Continue {}).expect("sent");
    }

    let exit = harness.wait(launch.as_mut());
    let stop_lines = harness
        .stops
        .borrow()
        .iter()
        .map(|stop| stop.line)
        .collect::<Vec<_>>();
    let resolutions = harness
        .breakpoint_resolutions
        .borrow()
        .iter()
        .map(|resolution| {
            (
                resolution.uri.to_string(),
                resolution
                    .breakpoints
                    .iter()
                    .map(|breakpoint| {
                        (
                            breakpoint.request_line,
                            breakpoint.verified.then_some(breakpoint.line),
                            breakpoint.message.clone(),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    let no_statement = Some("no statement starts on this line or a later line".to_owned());

    assert_eq!(
        (set[3].verified, set[3].message.as_deref()),
        (false, Some("line numbers start at 1"))
    );
    assert_eq!(
        resolutions,
        [
            (LIBRARY.to_owned(), vec![(Some(2), Some(3), None)]),
            (
                MAIN.to_owned(),
                vec![
                    (Some(3), Some(4), None),
                    (Some(5), Some(6), None),
                    (Some(99), None, no_statement)
                ]
            ),
            (
                other_file.to_owned(),
                vec![(
                    Some(1),
                    None,
                    Some("the program doesn't run this file".to_owned())
                )]
            ),
        ]
    );
    assert_eq!(stop_lines, [Some(4), Some(6), Some(3)]);
    assert_eq!(exit, Ok(Exit::Completion));
}

#[test]
fn should_log_a_logpoints_message_without_stopping() {
    let mut harness = Harness::new(&[(MAIN, LOOP)]);

    set_source_breakpoints(
        &mut harness,
        MAIN,
        vec![create_conditional_breakpoint(
            3,
            Some("i > 3"),
            None,
            Some("i is {i}, total {total}"),
        )],
    );

    let launch = harness.launch(true, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));
    assert!(harness.stops.borrow().is_empty());
    assert_eq!(
        *harness.logs.borrow(),
        [
            create_log("i is 4, total 6", 3),
            create_log("i is 5, total 10", 3)
        ]
    );
}

#[test]
fn should_finish_a_step_over_a_call_with_a_breakpoint_that_passes() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_source_breakpoints(
        &mut harness,
        MAIN,
        vec![
            create_breakpoint(6),
            create_conditional_breakpoint(2, Some("x > 100"), None, None),
        ],
    );

    let _launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    harness.step(StepMode::Over);
    harness.await_stops(2);

    assert_eq!(
        *harness.stops.borrow(),
        [
            create_stop(StopReason::Breakpoint, 6),
            create_stop(StopReason::Step, 7)
        ]
    );
}

#[test]
fn should_set_a_variable_and_a_maps_entry() {
    let mut harness = Harness::new(&[(
        MAIN,
        "data = {\"name\": \"neo\"}\nx = 1\nprint(x)\nprint(data.name)",
    )]);

    set_breakpoints(&mut harness, MAIN, &[3]);

    let mut launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    let scopes = harness.request(&Scopes { frame: 0 }).expect("scopes");
    let globals = harness
        .request(&Variables {
            reference: scopes[1].reference,
        })
        .expect("globals");
    let data = find_variable(&globals, "data");

    let x = harness
        .request(&SetVariable {
            reference: scopes[0].reference,
            name: "x".into(),
            value: "20 + 1".into(),
        })
        .expect("set");
    let name = harness
        .request(&SetVariable {
            reference: data.reference,
            name: "name".into(),
            value: "\"trinity\"".into(),
        })
        .expect("set");

    harness.editor.send(&Continue {}).expect("sent");

    let exit = harness.wait(launch.as_mut());

    assert_eq!(
        (x.value.as_str(), name.value.as_str()),
        ("21", "\"trinity\"")
    );
    assert_eq!(data.evaluate_name.as_deref(), Some("globals[\"data\"]"));
    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(*harness.terminal.print_log.borrow(), ["21\ntrinity"]);
}

#[test]
fn should_expand_an_evaluated_list() {
    let mut harness = Harness::new(&[(MAIN, PROGRAM)]);

    set_breakpoints(&mut harness, MAIN, &[7]);

    let _launch = pin!(harness.launch(true, false));

    harness.await_stops(1);

    let list = harness
        .request(&Evaluate {
            code: "[a, b, [a]]".into(),
        })
        .expect("evaluated")
        .expect("a value");
    let items = harness
        .request(&Variables {
            reference: list.reference,
        })
        .expect("items");

    assert_eq!(
        (list.value.as_str(), list.type_name.as_str()),
        ("[1, 2, [1]]", "list")
    );

    let items: Vec<(&str, &str, Option<&str>)> = items
        .iter()
        .map(|item| {
            (
                item.name.as_str(),
                item.value.as_str(),
                item.evaluate_name.as_deref(),
            )
        })
        .collect();

    assert_eq!(
        items,
        [
            ("0", "1", Some("([a, b, [a]])[0]")),
            ("1", "2", Some("([a, b, [a]])[1]")),
            ("2", "[1]", Some("([a, b, [a]])[2]"))
        ]
    );
}

#[test]
fn should_name_the_files_of_a_program_that_launches_itself() {
    let main = "#include \"/inc.src\"\n#import m from \"/mod.src\"\nimport_code(\"/lib.src\")\nwhat = \"\"\nif params.len > 0 then what = params[0]\nif what == \"\" then\n  for path in [program_path, home_dir + \"/copy\"]\n    if path != program_path then get_shell.host_computer.File(program_path).copy(home_dir, \"copy\")\n    for name in [\"inc\", \"mod\", \"lib\", \"main\"]\n      print path + \" \" + name + \"=\" + get_shell.launch(path, name)\n    end for\n  end for\nend if\nif what == \"inc\" then crash_inc\nif what == \"mod\" then m.crash\nif what == \"lib\" then crash_lib\nif what == \"main\" then x = [1][8]";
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

    let launch = harness.launch(false, false);
    let exit = harness.wait(launch);

    assert_eq!(exit, Ok(Exit::Completion));

    let crashes = [
        (
            "inc",
            5,
            "/project/inc.src line 2",
            ["/project/inc.src:2", "/project/main.src:14"].as_slice(),
        ),
        (
            "mod",
            6,
            "/project/mod.src line 3",
            &["/project/mod.src:3", "/project/main.src:15"],
        ),
        (
            "lib",
            7,
            "/project/lib.src line 3",
            &["/project/lib.src:3", "/project/main.src:16"],
        ),
        (
            "main",
            8,
            "/project/main.src line 17",
            &["/project/main.src:17"],
        ),
    ];
    let reference_output: Vec<String> = ["/home/test/myprogram", "/home/test/copy"]
        .iter()
        .flat_map(|path| {
            crashes.iter().flat_map(move |(name, index, at, call_stack)| {
                std::iter::once(format!(
                    "<color=red>Runtime Error: Index Error: list index ({index}) out of range (-1 to 0) [{at}]</color>"
                ))
                .chain(
                    call_stack
                        .iter()
                        .map(|frame| format!("<color=red>  {frame}</color>")),
                )
                .chain([format!("{path} {name}=1")])
            })
        })
        .collect();

    // A launched program's end sends the terminal, as Greybel's context loop does.
    assert_eq!(
        harness.terminal.print_log.borrow().join("\n"),
        reference_output.join("\n")
    );
}
