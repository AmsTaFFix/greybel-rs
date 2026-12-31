use std::rc::Rc;

use greybel_interpreter::{DebugControl, InterpreterOptions, RunResult};
use greybel_test_support::editor::io::PrintLog;
use greybel_test_support::future::block_on;
use greybel_test_support::interpreter::CodeInterpreter;
use greybel_test_support::interpreter::test_api::create_interpreter_with_options;

pub const PROGRAM: &str =
    "f = function(x)\n  y = x * 2\n  return y\nend function\na = 1\nb = f(a)\nprint b\nprint a + b";

pub fn create_debug_interpreter(code: &str) -> (CodeInterpreter, PrintLog, Rc<DebugControl>) {
    let options = InterpreterOptions {
        debug: true,
        ..InterpreterOptions::new(std::rc::Rc::new(
            duplex_scheduler::ManualClock::new_constant(),
        ))
    };
    let (mut interpreter, output) = create_interpreter_with_options(code, options);

    block_on(interpreter.start()).expect("starts");

    let control = DebugControl::new();

    interpreter
        .vm_mut()
        .expect("started")
        .set_debug_control(Rc::clone(&control));

    (interpreter, output, control)
}

pub fn create_paused_interpreter(
    code: &str,
    lines: &[u32],
) -> (CodeInterpreter, PrintLog, Rc<DebugControl>) {
    let (mut interpreter, output, control) = create_debug_interpreter(code);

    control.pause();
    resume(&mut interpreter);
    control.set_breakpoints(&uri(&interpreter), lines.iter().copied());

    (interpreter, output, control)
}

pub fn line(result: &RunResult) -> Option<u32> {
    match result {
        RunResult::Breakpoint(Some(location)) => Some(location.line),
        _ => None,
    }
}

pub fn resume(interpreter: &mut CodeInterpreter) -> RunResult {
    block_on(interpreter.resume()).expect("runs")
}

pub fn uri(interpreter: &CodeInterpreter) -> String {
    let frames = interpreter.vm().expect("started").frames();

    frames[0]
        .location
        .as_ref()
        .expect("a location")
        .uri
        .to_string()
}
