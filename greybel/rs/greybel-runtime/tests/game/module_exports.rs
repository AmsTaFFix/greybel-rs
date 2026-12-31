use std::time::Duration;

use duplex_transport::Error;

use crate::support::editor::{Exit, LaunchFailure};
use crate::support::game::run_game_test;
use crate::support::{Harness, MAIN};

const MODULE: &str = "file:///project/m.src";
const INCLUDE: &str = "file:///project/inc.src";
const PROGRAMS: [[(&str, &str); 3]; 2] = [
    [
        (MAIN, "#import m from \"m.src\"\nprint(m)"),
        (MODULE, "export a = 1\n#include \"inc.src\"\nexport c = 3"),
        (INCLUDE, "export b = 2"),
    ],
    [
        (MAIN, "#import m from \"m.src\"\nprint(m)"),
        (MODULE, "#include \"inc.src\"\nexport c = 3"),
        (INCLUDE, "export b = 2"),
    ],
];
const REFUSAL: &str = "/project/inc.src:1:1: `export` only works in a module loaded with `#import`";
const OUTPUTS: [&str; 2] = ["{\"a\": 1, \"b\": 2, \"c\": 3}", "{\"b\": 2, \"c\": 3}"];

#[test]
fn should_keep_the_exports_of_a_module_across_its_includes_in_the_game() {
    let simulator_outputs: Vec<(Option<Exit>, String)> = PROGRAMS
        .iter()
        .map(|files| {
            let mut simulator = Harness::new(files);
            let launch = simulator.launch(false, false);
            let exit = simulator.wait_with_advance(launch, Duration::from_millis(50));

            (exit.ok(), simulator.terminal.print_log.borrow().join("\n"))
        })
        .collect();
    let mut game_outputs = Vec::new();
    let game_outputs_ref = &mut game_outputs;

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for files in &PROGRAMS {
            let mut harness = Harness::new(files);
            let launch = harness.launch_in_game(port, false);
            let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

            game_outputs_ref.push((exit.ok(), harness.terminal.print_log.borrow().join("\n")));
        }
    });

    let expectations: Vec<(Option<Exit>, String)> = OUTPUTS
        .iter()
        .map(|&output| (Some(Exit::Completion), output.to_owned()))
        .collect();

    assert_eq!(
        [simulator_outputs, game_outputs],
        [expectations.clone(), expectations],
        "simulator, game"
    );
}

#[test]
fn should_refuse_an_export_in_an_include_of_the_entry_file_in_the_game() {
    let files = [
        (MAIN, "#include \"inc.src\"\nprint(x)"),
        (INCLUDE, "export x = 1"),
    ];
    let mut simulator = Harness::new(&files);
    let launch = simulator.launch(false, false);
    let simulator_exit = simulator.wait_with_advance(launch, Duration::from_millis(50));

    assert!(
        matches!(
            &simulator_exit,
            Err(Error::Failure(LaunchFailure::Invalid { message, .. }))
                if message.starts_with(REFUSAL)
        ),
        "{simulator_exit:?}"
    );

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&files);
        let launch = harness.launch_in_game(port, false);
        let game_exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert!(
            matches!(
                &game_exit,
                Err(Error::Failure(LaunchFailure::Invalid { message, .. }))
                    if message.starts_with(REFUSAL)
            ),
            "{game_exit:?}"
        );
        assert!(harness.terminal.print_log.borrow().is_empty());
    });
}
