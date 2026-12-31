use std::time::Duration;

use crate::support::editor::Exit;
use crate::support::game::run_game_test;
use crate::support::{Harness, MAIN};

const PROGRAMS: [&str; 6] = [
    "a = [1, 2]\na.removeVal(1)",
    "s = \"text\"\ns.removeVal(1)",
    "n = 5\nn.removeVal(1)",
    "m = {}\nm.removeVal(1)",
    "f = @print\nf.removeVal(1)",
    "x = null\nx.removeVal(1)",
];

#[test]
fn should_fail_a_missing_member_with_the_message_of_the_game() {
    let simulator_failures: Vec<(String, u32)> = PROGRAMS
        .iter()
        .map(|program| {
            let mut simulator = Harness::new(&[(MAIN, program)]);
            let launch = simulator.launch(false, false);
            let Ok(Exit::Crash { message, stack }) =
                simulator.wait_with_advance(launch, Duration::from_millis(50))
            else {
                panic!("{program:?} fails in the simulator");
            };

            (message, stack[0].line)
        })
        .collect();

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        for (program, (message, line)) in PROGRAMS.iter().zip(simulator_failures) {
            let mut harness = Harness::new(&[(MAIN, program)]);
            let launch = harness.launch_in_game(port, false);
            let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
            let Ok(Exit::Crash {
                message: game_message,
                stack,
            }) = exit
            else {
                panic!("{program:?} fails in the game: {exit:?}");
            };

            // Grey Hack's terminal starts every runtime failure with "Runtime Error: ".
            assert_eq!(
                game_message,
                format!("Runtime Error: {message}"),
                "{program:?}"
            );
            assert_eq!(stack[0].line, line, "{program:?}");
        }
    });
}
