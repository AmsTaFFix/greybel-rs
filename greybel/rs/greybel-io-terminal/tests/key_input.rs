use std::fs::File;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::{env, thread};

use greybel_io::{Echo, NullIo, Stdin};
use greybel_io_terminal::TerminalStdin;
use rustix::pty::{self, OpenptFlags};
use rustix::termios::{self, InputModes, LocalModes};

const PROGRAM_VARIABLE: &str = "GREYBEL_KEY_POLL_PROGRAM";
const PROGRAM_TEST: &str = "key_input::key_poll_program";
const RELEASE_DELAY_VARIABLE: &str = "GREYBEL_KEY_RELEASE_DELAY";
const RELEASE_PROGRAM_TEST: &str = "key_input::key_release_program";
const POLL_PAUSE: Duration = Duration::from_millis(300);
const RELEASE_PAUSE: Duration = Duration::from_millis(600);
const RUN_TIMEOUT: Duration = Duration::from_secs(30);
const READY: &str = "ready";
const END: &str = "end";
/// crossterm requests the keyboard enhancement flags and the primary device attributes; a terminal without
/// enhancement responds only to the latter.
const ATTRIBUTE_QUERY: &str = "\x1b[c";
const ATTRIBUTE_RESPONSE: &[u8] = b"\x1b[?62c";

#[test]
fn key_poll_program() {
    if env::var_os(PROGRAM_VARIABLE).is_none() {
        return;
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let stdin = TerminalStdin::new(Rc::new(NullIo));
    let poll = || runtime.block_on(stdin.try_read_key("")).unwrap();

    poll();

    for name in ["first", "second"] {
        println!("{READY}");
        thread::sleep(POLL_PAUSE);
        println!("{name} {:?}", poll());
    }

    println!("{READY}");

    let line = runtime
        .block_on(stdin.read_line("", Echo::Visible))
        .unwrap();

    println!("line {line:?}");
    poll();
    drop(stdin);
    println!("{END}");
}

#[test]
fn key_release_program() {
    let Some(release_delay) = env::var_os(RELEASE_DELAY_VARIABLE) else {
        return;
    };
    let release_delay = Duration::from_millis(release_delay.to_str().unwrap().parse().unwrap());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let stdin = TerminalStdin::new(Rc::new(NullIo)).with_key_release_delay(release_delay);
    let poll = || runtime.block_on(stdin.try_read_keys("")).unwrap();

    poll();
    println!("{READY}");
    thread::sleep(POLL_PAUSE);

    let press = poll();

    thread::sleep(RELEASE_PAUSE);
    println!("keys {:?} {:?}", press.active_keys, poll().active_keys);
    drop(stdin);
    println!("{END}");
}

#[test]
fn should_count_a_tap_as_down_for_the_key_release_delay() {
    let run = |release_delay: &str| {
        ProgramRun::start_with(
            RELEASE_PROGRAM_TEST,
            (RELEASE_DELAY_VARIABLE, release_delay),
            &[b"d"],
        )
        .output
    };
    let short = run("100");
    let long = run("2000");

    assert!(short.contains("keys [Char('d')] []"), "{short:?}");
    assert!(long.contains("keys [Char('d')] [Char('d')]"), "{long:?}");
}

#[test]
fn should_read_enter_typed_between_polls() {
    let run = ProgramRun::start(&[b"\r", b"x", b"abc\r"]);

    assert!(run.output.contains("first Some(Enter)"), "{:?}", run.output);
}

#[test]
fn should_not_echo_keys_typed_between_polls() {
    let run = ProgramRun::start(&[b"\r", b"x", b"abc\r"]);

    assert!(
        run.output.contains(&format!(
            "{READY}\r\nfirst Some(Enter)\r\n{READY}\r\nsecond Some(Char('x'))\r\n"
        )),
        "{:?}",
        run.output
    );
}

#[test]
fn should_read_lines_with_echo_after_polls() {
    let run = ProgramRun::start(&[b"\r", b"x", b"abc\r"]);

    assert!(
        run.output
            .contains(&format!("{READY}\r\nabc\r\nline \"abc\"\r\n")),
        "{:?}",
        run.output
    );
}

#[test]
fn should_restore_the_terminal_mode_after_polls() {
    let run = ProgramRun::start(&[b"\r", b"x", b"abc\r"]);
    let mode = termios::tcgetattr(&run.terminal).unwrap();

    assert!(
        mode.local_modes
            .contains(LocalModes::ICANON | LocalModes::ECHO)
    );
    assert!(mode.input_modes.contains(InputModes::ICRNL));
}

struct ProgramRun {
    output: String,
    terminal: File,
}

impl ProgramRun {
    fn start(keys: &[&[u8]]) -> Self {
        Self::start_with(PROGRAM_TEST, (PROGRAM_VARIABLE, "1"), keys)
    }

    fn start_with(test: &str, variable: (&str, &str), keys: &[&[u8]]) -> Self {
        let controller = pty::openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();

        pty::grantpt(&controller).unwrap();
        pty::unlockpt(&controller).unwrap();

        let name = pty::ptsname(&controller, Vec::new()).unwrap();
        let terminal = File::options()
            .read(true)
            .write(true)
            .open(name.to_str().unwrap())
            .unwrap();
        let mut child = Command::new(env::current_exe().unwrap())
            .args([test, "--exact", "--nocapture", "--test-threads=1"])
            .env(variable.0, variable.1)
            .stdin(terminal.try_clone().unwrap())
            .stdout(terminal.try_clone().unwrap())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut controller = File::from(controller);
        let chunks = Self::read_chunks(controller.try_clone().unwrap());
        let deadline = Instant::now() + RUN_TIMEOUT;
        let mut output = String::new();
        let mut key_count = 0;
        let mut has_response = false;

        while !output.contains(END) {
            let timeout = deadline.saturating_duration_since(Instant::now());
            let chunk = chunks
                .recv_timeout(timeout)
                .unwrap_or_else(|_| panic!("the program stopped before {END}: {output:?}"));

            output.push_str(&String::from_utf8_lossy(&chunk));

            if !has_response && output.contains(ATTRIBUTE_QUERY) {
                controller.write_all(ATTRIBUTE_RESPONSE).unwrap();
                has_response = true;
            }

            while key_count < keys.len() && output.matches(READY).count() > key_count {
                let key = keys[key_count];

                if key.len() > 1 && key.ends_with(b"\r") {
                    Self::wait_for_line_mode(&terminal, deadline, &output);
                }

                controller.write_all(key).unwrap();
                key_count += 1;
            }
        }

        child.wait().unwrap();

        Self { output, terminal }
    }

    /// A line typed while the program still polls keys would arrive in raw mode, where `\r` doesn't end a line.
    fn wait_for_line_mode(terminal: &File, deadline: Instant, output: &str) {
        loop {
            let mode = termios::tcgetattr(terminal).unwrap();

            if mode.local_modes.contains(LocalModes::ICANON)
                && mode.input_modes.contains(InputModes::ICRNL)
            {
                return;
            }

            assert!(
                Instant::now() < deadline,
                "the program didn't read a line: {output:?}"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn read_chunks(mut controller: File) -> Receiver<Vec<u8>> {
        let (sender, receiver) = mpsc::channel();

        thread::spawn(move || {
            let mut buffer = [0; 1024];

            while let Ok(count @ 1..) = controller.read(&mut buffer) {
                if sender.send(buffer[..count].to_vec()).is_err() {
                    break;
                }
            }
        });

        receiver
    }
}
