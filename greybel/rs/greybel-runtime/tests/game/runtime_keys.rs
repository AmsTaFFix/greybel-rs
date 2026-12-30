use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use duplex_scheduler::Clock as _;
use greybel_io::{Key, KeyPollResult};
use greybel_io_web::protocol::provider::PollKey;

use crate::support::editor::{Environment, Exit, Launch, LaunchFailure};
use crate::support::game::{run_game_frame_interval_test, run_game_test};
use crate::support::terminal_keys::TerminalKeySource;
use crate::support::{Harness, MAIN, create_mock_launch};

/// Frames as slow as the game's while its window is behind other windows on macOS.
const FRAME: Duration = Duration::from_secs(2);

/// Snapshots reach the program up to 100 ms plus 250 ms after a change; the remainder covers the program's loop and the
/// start of the key schedule after the program prints "ready".
const LATENCY: f64 = 0.6;

struct ScheduledKey {
    key: Key,
    name: &'static str,
    press: f64,
    release: f64,
}

const KEYS: [ScheduledKey; 3] = [
    ScheduledKey {
        key: Key::Char('w'),
        name: "w",
        press: 0.5,
        release: 2.0,
    },
    ScheduledKey {
        key: Key::Right,
        name: "RightArrow",
        press: 2.5,
        release: 3.5,
    },
    ScheduledKey {
        key: Key::Left,
        name: "LeftArrow",
        press: 4.0,
        release: 5.0,
    },
];

struct Observation {
    time: f64,
    active_keys: Vec<String>,
    presses: Vec<String>,
}

#[test]
fn should_report_each_key_from_its_press_to_its_release_while_frames_are_slow() {
    run_game_frame_interval_test(env!("CARGO_TARGET_TMPDIR"), FRAME, |port| async move {
        let source = r#"#import greybel from "greybel:util"
greybel.init
print("ready")
last = ""
t0 = time
while time - t0 < 6
	k = greybel.active_keys.join("+")
	h = []
	for p in greybel.key_history
		h.push(p.key)
	end for
	if k != last or h.len then
		print(round((time - t0) * 100) / 100 + " active=" + k + " presses=" + h.join(","))
		last = k
	end if
	wait(0.03)
end while
"#;
        let (exit, output) = run_with_keys(source, port).await;
        let observations = read_observations(&output);
        let presses: Vec<&str> = observations
            .iter()
            .flat_map(|observation| observation.presses.iter().map(String::as_str))
            .collect();

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert_eq!(presses, ["w", "RightArrow", "LeftArrow"], "{output}");

        for key in &KEYS {
            let is_active = |observation: &&Observation| {
                observation
                    .active_keys
                    .iter()
                    .any(|active| active == key.name)
            };
            let press = observations
                .iter()
                .find(is_active)
                .unwrap_or_else(|| panic!("{} is never active:\n{output}", key.name));
            let release = observations
                .iter()
                .find(|observation| observation.time > press.time && !is_active(observation))
                .unwrap_or_else(|| panic!("{} is never released:\n{output}", key.name));

            assert!(
                press.time >= key.press && press.time <= key.press + LATENCY,
                "{} active at {}:\n{output}",
                key.name,
                press.time
            );
            assert!(
                release.time >= key.release && release.time <= key.release + LATENCY,
                "{} released at {}:\n{output}",
                key.name,
                release.time
            );
        }
    });
}

#[test]
fn should_return_keys_to_poll_input_without_greybel_init_while_frames_are_slow() {
    run_game_frame_interval_test(env!("CARGO_TARGET_TMPDIR"), FRAME, |port| async move {
        let source = r#"print("ready")
keys = []
t0 = time
while time - t0 < 6
	key = poll_input
	if key != "" and (keys.len == 0 or keys[-1] != key) then keys.push(key)
	wait(0.1)
end while
print("keys " + keys.join(","))
"#;
        let (exit, output) = run_with_keys(source, port).await;

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert!(output.contains("keys w,RightArrow,LeftArrow"), "{output}");
    });
}

#[test]
fn should_relay_an_active_key_in_a_terminal_without_key_ups_until_its_repeats_end() {
    run_game_frame_interval_test(env!("CARGO_TARGET_TMPDIR"), FRAME, |port| async move {
        let source = r#"#import greybel from "greybel:util"
greybel.init
print("ready")
states = [""]
t0 = time
while time - t0 < 6
	k = greybel.active_keys.join("+")
	if states[-1] != k then states.push(k)
	wait(0.03)
end while
print("states [" + states.join("|") + "]")
"#;
        let characters = TerminalKeySource::create_characters(Key::Char('d'), 2_000, 8_000);
        let (exit, output) = run_with_terminal_characters(source, port, characters).await;

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert!(output.contains("states [|d|]"), "{output}");
    });
}

#[test]
fn should_relay_a_tap_for_one_poll_input_read_from_a_terminal_without_key_ups() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
greybel.init
print("ready")
reads = []
t0 = time
while time - t0 < 6
	key = greybel.poll_input
	if key != "" then reads.push(key)
	wait(0.1)
end while
print("reads [" + reads.join(",") + "]")
"#;
        let characters = [
            vec![(2_000, Key::Char('a'))],
            TerminalKeySource::create_characters(Key::Char('d'), 6_000, 12_000),
        ]
        .concat();
        let (exit, output) = run_with_terminal_characters(source, port, characters).await;
        let reads: Vec<&str> = output
            .lines()
            .find_map(|line| line.strip_prefix("reads ["))
            .and_then(|reads| reads.strip_suffix(']'))
            .unwrap_or_else(|| panic!("no reads:\n{output}"))
            .split(',')
            .collect();

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert_eq!(reads.first(), Some(&"a"), "{output}");
        assert!(reads[1..].iter().all(|read| *read == "d"), "{output}");
        assert!(reads.len() > 3, "{output}");
    });
}

async fn run_with_terminal_characters(
    source: &str,
    port: u16,
    characters: Vec<(u64, Key)>,
) -> (Result<Exit, duplex_transport::Error<LaunchFailure>>, String) {
    let mut harness = Harness::new(&[(MAIN, source)]);
    let print_log = Rc::clone(&harness.terminal.print_log);
    let clock = harness.scheduler();
    let ready = Cell::new(None::<Duration>);
    let previous_time = Cell::new(0);

    harness.page().handle(move |_: PollKey, response, _next| {
        if ready.get().is_none() && print_log.borrow().iter().any(|text| text == "ready") {
            ready.set(Some(clock.now()));
        }

        let Some(ready) = ready.get() else {
            response.respond(KeyPollResult::default());

            return;
        };
        let time = u64::try_from(clock.now().saturating_sub(ready).as_millis()).unwrap();
        let presses: Vec<Key> = characters
            .iter()
            .filter(|(character_time, _)| {
                *character_time <= time && *character_time > previous_time.get()
            })
            .map(|(_, key)| *key)
            .collect();

        previous_time.set(time);
        response.respond(KeyPollResult {
            key: presses.last().copied(),
            presses: Some(presses),
            active_keys: None,
        });
    });

    let launch = harness.send_launch(&Launch {
        environment: Environment::Game { port },
        program_name: "runtime".into(),
        key_release_delay: Some(TerminalKeySource::RELEASE_DELAY),
        ..create_mock_launch(false, false)
    });
    let exit = harness
        .wait_on_io_with_advance(launch, super::RUN_TIME, Duration::from_millis(20))
        .await;
    let output = harness.terminal.print_log.borrow().join("\n");

    (exit, output)
}

async fn run_with_keys(source: &str, port: u16) -> (Result<Exit, String>, String) {
    let mut harness = Harness::new(&[(MAIN, source)]);
    let print_log = Rc::clone(&harness.terminal.print_log);
    let ready = Cell::new(None::<Instant>);

    let previous_key = Cell::new(None::<Key>);

    harness.page().handle(move |_: PollKey, response, _next| {
        if ready.get().is_none() && print_log.borrow().iter().any(|text| text == "ready") {
            ready.set(Some(Instant::now()));
        }

        let key = ready.get().and_then(|ready| {
            let elapsed = ready.elapsed().as_secs_f64();

            KEYS.iter()
                .find(|key| elapsed >= key.press && elapsed < key.release)
                .map(|key| key.key)
        });

        // A key is pressed at the first poll that finds it down, as a page reports presses since the previous poll.
        let press = key.filter(|key| previous_key.replace(Some(*key)) != Some(*key));

        if key.is_none() {
            previous_key.set(None);
        }

        response.respond(KeyPollResult {
            key,
            presses: press.into_iter().collect::<Vec<_>>().into(),
            active_keys: Some(key.into_iter().collect()),
        });
    });

    let launch = harness.launch_in_game(port, false);
    let exit = harness
        .wait_on_io_with_advance(launch, super::RUN_TIME, Duration::from_millis(20))
        .await
        .map_err(|error| format!("{error:?}"));
    let output = harness.terminal.print_log.borrow().join("\n");

    (exit, output)
}

fn read_observations(output: &str) -> Vec<Observation> {
    output
        .lines()
        .filter_map(|line| {
            let (time, remainder) = line.split_once(" active=")?;
            let (active_keys, presses) = remainder.split_once(" presses=")?;
            let split = |text: &str, separator: char| {
                text.split(separator)
                    .filter(|part| !part.is_empty())
                    .map(str::to_owned)
                    .collect()
            };

            Some(Observation {
                time: time.parse().ok()?,
                active_keys: split(active_keys, '+'),
                presses: split(presses, ','),
            })
        })
        .collect()
}
