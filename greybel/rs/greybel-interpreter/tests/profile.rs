use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::ManualClock;
use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_interpreter::{
    Api, Clock, FunctionProfile, Interpreter, InterpreterOptions, Profile, ProfileFlags, Sleep,
    Value, native, natives,
};
use greybel_test_support::future::block_on;
use greybel_test_support::interpreter::capture_stdout;
use greybel_test_support::interpreter::test_api::TEST_API;

use crate::support::greyscript::MAIN;

#[derive(Clone)]
struct ProfileClock(ManualClock);

impl Clock for ProfileClock {
    fn now(&self) -> Duration {
        self.0.advance(Duration::from_micros(1));

        self.0.now()
    }

    fn sleep(&self, delay: Duration) -> Sleep {
        self.0.sleep(delay)
    }
}

#[native(label = "print")]
fn print(_value: &Value) {}

#[native(label = "wait")]
async fn wait(#[host] clock: Rc<dyn Clock>, seconds: f64) {
    clock.sleep(Duration::from_secs_f64(seconds)).await;
}

#[test]
fn should_profile_script_calls_natives_recursion_and_waits() {
    let code = "render = {}\nrender.wallColumn = function\n  print(\"column\")\nend function\na = function\n  render.wallColumn\n  render.wallColumn\n  render.wallColumn\nend function\nrecurse = function(n)\n  if n > 0 then recurse(n - 1)\nend function\nwaiter = function\n  wait(0.05)\nend function\na\nrecurse(3)\nwaiter";
    let (_, options) = capture_stdout(InterpreterOptions {
        dialect: Dialect::GreyScript,
        target: MAIN.to_owned(),
        profile: ProfileFlags::FUNCTIONS,
        ..InterpreterOptions::new(Rc::new(ProfileClock(ManualClock::advance_on_sleep())))
    });
    let provider = [(MAIN, code)].into_iter().collect::<MemoryProvider>();
    let mut interpreter =
        Interpreter::new(options, provider).with_api(Api::new().set_globals(natives![print, wait]));

    block_on(interpreter.run()).expect("runs");

    let profile = interpreter.take_profile().expect("a profile");
    let column = function(&profile, "render.wallColumn");
    let caller = function(&profile, "a");
    let recursion = function(&profile, "recurse");
    let waiter = function(&profile, "waiter");
    let print = function(&profile, "native print");
    let wait = function(&profile, "native wait");

    assert_eq!(column.calls, 3);
    assert_eq!(
        column.location.as_ref().map(|location| location.line),
        Some(3)
    );
    assert!(column.self_time > Duration::ZERO);
    assert!(column.last_call > Duration::ZERO);
    assert!(waiter.last_call > column.last_call);
    assert_eq!(caller.calls, 1);
    assert!(caller.total >= column.total);
    assert!(caller.self_time < caller.total);
    assert_eq!(recursion.calls, 4);
    assert!(recursion.total >= recursion.self_time);
    assert!(recursion.self_time > Duration::ZERO);
    assert_eq!(waiter.calls, 1);
    assert!(waiter.wait_time >= Duration::from_millis(50));
    assert!(waiter.total >= waiter.wait_time);
    assert_eq!(print.calls, 3);
    assert!(print.location.is_none());
    assert!(print.total >= print.self_time);
    assert_eq!(wait.calls, 1);
    assert!(wait.wait_time >= Duration::from_millis(50));
    assert!(wait.total >= wait.wait_time);
    assert!(
        profile
            .functions
            .windows(2)
            .all(|pair| pair[0].self_time >= pair[1].self_time)
    );
    assert!(interpreter.take_profile().is_none());
}

#[test]
fn should_finish_active_profile_frames_after_an_error() {
    let (_, options) = capture_stdout(InterpreterOptions {
        dialect: Dialect::GreyScript,
        target: MAIN.to_owned(),
        profile: ProfileFlags::FUNCTIONS,
        ..InterpreterOptions::new(Rc::new(ProfileClock(ManualClock::advance_on_sleep())))
    });
    let provider = [(MAIN, "f = function\n  return missing_name\nend function\nf")]
        .into_iter()
        .collect::<MemoryProvider>();
    let mut interpreter = Interpreter::new(options, provider).with_api(TEST_API);

    block_on(interpreter.run()).expect_err("fails");

    let profile = interpreter.take_profile().expect("a profile");
    let function = function(&profile, "f");

    assert_eq!(function.calls, 1);
    assert!(function.total >= function.self_time);
}

#[test]
fn should_profile_lines_without_waits() {
    let code =
        "total = 0\nfor i in [1] * 50\n  total = total + i\nend for\nwait(0.05)\nprint(total)";
    let run = |profile| {
        let (_, options) = capture_stdout(InterpreterOptions {
            dialect: Dialect::GreyScript,
            target: MAIN.to_owned(),
            profile,
            ..InterpreterOptions::new(Rc::new(ProfileClock(ManualClock::advance_on_sleep())))
        });
        let provider = [(MAIN, code)].into_iter().collect::<MemoryProvider>();
        let mut interpreter = Interpreter::new(options, provider)
            .with_api(Api::new().set_globals(natives![print, wait]));

        block_on(interpreter.run()).expect("runs");

        interpreter.take_profile().expect("a profile")
    };

    let profile = run(ProfileFlags::FUNCTIONS | ProfileFlags::LINES);
    let lines_only = run(ProfileFlags::LINES);
    let without_lines = run(ProfileFlags::FUNCTIONS);
    let line = |number: u32| {
        profile
            .lines
            .iter()
            .find(|line| line.location.line == number)
            .unwrap_or_else(|| panic!("no profile for line {number}: {:?}", profile.lines))
    };

    assert_eq!(line(3).hits, 50);
    assert_eq!(line(1).hits, 1);
    assert!(line(3).self_time > line(1).self_time);
    assert!(line(5).self_time < Duration::from_millis(50));
    assert!(
        profile
            .lines
            .windows(2)
            .all(|pair| pair[0].self_time >= pair[1].self_time)
    );
    assert!(without_lines.lines.is_empty());
    assert!(lines_only.functions.is_empty());
    assert_eq!(lines_only.lines.len(), profile.lines.len());
}

fn function<'a>(profile: &'a Profile, name: &str) -> &'a FunctionProfile {
    profile
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no profile for {name}: {:?}", profile.functions))
}
