use std::time::Duration;

use crate::support::editor::Exit;
use crate::support::game::run_game_test;
use crate::support::{Harness, MAIN};

const NUMBER_TEXT: &str = r#"numbers = [12.5, -12.5, 1 / 256, -1 / 256, 1 / 3, 2 / 3, 359.9945068359375, 0.1 + 0.2, 1234.56789, 45.123456789]
numbers = numbers + [0.0000015, 0.0000025, 1.0000005, 7.0000005, 100.0000004, 0.1234565, 8388607.99609375, 65535.99]
numbers = numbers + [0.0000001, -0.0000004, 0.00000095367431640625, 12345678901.5, -98765432109.25, 1e15 + 0.5, 90, -45, 0]
for number in numbers
	print(number)
end for
"#;

#[test]
fn should_print_the_numbers_of_command_lines_as_the_simulator_does_in_the_game() {
    let mut simulator = Harness::new(&[(MAIN, NUMBER_TEXT)]);
    let launch = simulator.launch(false, false);
    let exit = simulator.wait_with_advance(launch, Duration::from_millis(50));
    let reference = simulator.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(Exit::Completion), "{reference}");

    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, NUMBER_TEXT)]);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        println!("NUMBER_TEXT {}", output.replace('\n', " "));
        assert_eq!(output, reference);
    });
}
