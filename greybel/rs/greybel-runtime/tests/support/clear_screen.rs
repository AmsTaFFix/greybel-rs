use std::fmt::Debug;
use std::time::Duration;

use greybel_io::Output;
use greybel_terminal_extension::CommandBatch;
use greybel_test_support::game::headless::RUN_TIME;

use super::editor::{Exit, GameCapture};
use super::{Harness, MAIN};

pub const DISCARD_PROGRAM: &str = "print(\"one\")\nclear_screen\nprint(\"two\")";
pub const DELIVERY_PROGRAM: &str = "print(\"one\")\nwait(0.01)\nclear_screen\nprint(\"two\")";
pub const COOLDOWN_PROGRAM: &str = "clear_screen\nclear_screen";
pub const COOLDOWN_ERROR: &str =
    "You must wait 0.1 seconds before you can launch clear_screen again";
pub const COMMAND_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import { extension, create_line } from "greybel:extension"
#import codec from "greybel:termbase/terminal-extension"
native_print = @print
native_clear_screen = @clear_screen
greybel.init
before = term.size
command = codec.encode_resize(800, 400)
// Numbered as the library numbers its lines, so the terminal counts it missing.
native_print(create_line(extension.queue.take_sequence, [command[0]], [command[1]]))
native_clear_screen
// A raw command line isn't a window change of the library, so the next term.size requests it from the terminal.
extension.window_change += 1
size = term.size
print("raw " + (size.width == before.width and size.height == before.height))
wait(0.2)
term.resize(800, 400)
clear_screen
size = term.size
print("library " + size.width + "x" + size.height)
for attempt in range(1, 40)
	state = term.state
	if state.missing_line_count > 0 then break
	wait(0.05)
end for
print("missing " + state.missing_line_count + " failures " + state.failure_count)
wait(0.2)
"#;
/// The terminal applies a commit's commands when it reads the prompt, so they are no output `clear_screen` discards.
pub const COMMIT_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
native_clear_screen = @clear_screen
greybel.init
transaction = greybel.Transaction.create
transaction.begin
scene.palette(["ff0000"])
view = scene.Scene.create(0, 0, 8, 8, 2)
view.add_rectangle(0, 0, 8, 8, "ff0000")
view.show
result = transaction.commit
native_clear_screen
print("applied " + result.is_applied)
wait(0.2)
"#;

pub struct ClearScreenRecord;

impl ClearScreenRecord {
    pub const CAPTURE: GameCapture = GameCapture {
        width: 640,
        height: 360,
        frames: false,
    };
    const STEP: Duration = Duration::from_millis(5);

    pub fn simulate(source: &str) -> (Harness, Result<Exit, String>) {
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch(false, false);
        let exit = harness
            .wait_with_advance(launch, Self::STEP)
            .map_err(|error| error.to_string());

        (harness, exit)
    }

    pub async fn run_in_game(port: u16, source: &str) -> (Harness, Result<Exit, String>) {
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(port, false, Some(Self::CAPTURE));
        let exit = harness
            .wait_on_io(launch, RUN_TIME)
            .await
            .map_err(|error| error.to_string());

        (harness, exit)
    }

    pub fn read_entries(harness: &Harness) -> Vec<String> {
        harness
            .terminal
            .batches
            .borrow()
            .iter()
            .flatten()
            .flat_map(|entry| match entry {
                Output::Print { text, .. } => text
                    .split('\n')
                    .filter(|line| !CommandBatch::is_line(line))
                    .map(str::to_owned)
                    .collect(),
                Output::Clear => vec!["(clear)".to_owned()],
            })
            .collect()
    }

    pub fn assert_discard(harness: &Harness, exit: &Result<Exit, impl Debug>) {
        let entries = Self::read_entries(harness);
        let lines: Vec<&str> = entries.iter().map(String::as_str).collect();

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert!(
            !lines.contains(&"one") && lines.ends_with(&["(clear)", "two"]),
            "{lines:?}"
        );
    }

    pub fn assert_delivery(harness: &Harness, exit: &Result<Exit, impl Debug>) {
        let entries = Self::read_entries(harness);
        let lines: Vec<&str> = entries.iter().map(String::as_str).collect();

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert!(lines.ends_with(&["one", "(clear)", "two"]), "{lines:?}");
    }

    pub fn assert_commands(harness: &Harness, exit: &Result<Exit, impl Debug>) {
        let entries = Self::read_entries(harness);

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert!(entries.iter().any(|line| line == "raw 1"), "{entries:?}");
        assert!(
            entries.iter().any(|line| line == "library 800x400"),
            "{entries:?}"
        );
        assert!(
            entries.iter().any(|line| line == "missing 1 failures 0"),
            "{entries:?}"
        );
    }

    pub fn assert_commit(harness: &Harness, exit: &Result<Exit, impl Debug>) {
        let entries = Self::read_entries(harness);

        assert!(matches!(exit, Ok(Exit::Completion)), "{exit:?}");
        assert!(
            entries.iter().any(|line| line == "applied 1"),
            "{entries:?}"
        );
    }

    /// Grey Hack's terminal starts the message with "Runtime Error: ", which the simulator's surfaces add.
    pub fn assert_cooldown(exit: &Result<Exit, impl Debug>, prefix: &str) {
        let Ok(Exit::Crash { message, stack }) = exit else {
            panic!("expected a failure, got {exit:?}");
        };

        assert_eq!(*message, format!("{prefix}{COOLDOWN_ERROR}"));
        assert_eq!(stack.first().map(|location| location.line), Some(2));
    }
}
