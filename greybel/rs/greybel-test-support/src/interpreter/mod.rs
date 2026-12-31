pub mod natives;
pub mod test_api;

use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greybel_documents::AsyncResourceProvider;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_interpreter::{
    Clock, InstructionBudget, Interpreter, InterpreterError, InterpreterOptions, Register,
    RunResult, RuntimeError, Scheduler, Stdout,
};

use crate::editor::io::{CapturedStdout, MarkedStdout, PrintLog};
use crate::future::block_on;

#[must_use]
pub fn create_constant_clock() -> Rc<dyn Clock> {
    Rc::new(ManualClock::new_constant())
}

#[must_use]
pub fn create_constant_clock_options() -> InterpreterOptions {
    InterpreterOptions::new(create_constant_clock())
}

#[must_use]
pub fn create_snapshot_options() -> (Rc<MarkedStdout>, InterpreterOptions) {
    let stdout = Rc::new(MarkedStdout::default());
    let options = InterpreterOptions {
        stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
        ..create_constant_clock_options()
    };

    (stdout, options)
}

#[must_use]
pub fn capture_stdout(options: InterpreterOptions) -> (PrintLog, InterpreterOptions) {
    let print_log = PrintLog::default();
    let options = InterpreterOptions {
        stdout: Rc::new(CapturedStdout(Rc::clone(&print_log))),
        ..options
    };

    (print_log, options)
}

pub const INLINE: &str = "unknown";

#[must_use]
pub fn create_inline_provider(code: &str) -> MemoryProvider {
    [(INLINE, code)].into_iter().collect()
}

pub type CodeInterpreter<S = InstructionBudget> = Interpreter<MemoryProvider, S>;

pub fn create_interpreter_with_api(
    code: &str,
    options: InterpreterOptions,
    api: impl Register + 'static,
) -> (CodeInterpreter, PrintLog) {
    let (print_log, options) = capture_stdout(InterpreterOptions {
        target: INLINE.to_owned(),
        ..options
    });
    let interpreter = Interpreter::new(options, create_inline_provider(code)).with_api(api);

    (interpreter, print_log)
}

pub fn resume_to_end<P: AsyncResourceProvider, S: Scheduler>(
    interpreter: &mut Interpreter<P, S>,
) -> Result<(), InterpreterError> {
    loop {
        match block_on(interpreter.resume())? {
            RunResult::Complete => return Ok(()),
            RunResult::Breakpoint(_) => interpreter
                .vm_mut()
                .expect("started")
                .set_breakpoints(false),
        }
    }
}

pub fn run_to_end<P: AsyncResourceProvider, S: Scheduler>(
    interpreter: &mut Interpreter<P, S>,
) -> Result<(), InterpreterError> {
    block_on(interpreter.start())?;

    resume_to_end(interpreter)
}

#[must_use]
pub fn extract_runtime_error(error: InterpreterError) -> RuntimeError {
    match error {
        InterpreterError::Runtime(error) => error,
        other => panic!("{other}"),
    }
}

#[must_use]
pub fn extract_runtime_error_from_result(
    result: Result<(), InterpreterError>,
) -> Option<RuntimeError> {
    result.err().map(extract_runtime_error)
}

#[must_use]
pub fn format_error_report(error: &RuntimeError) -> String {
    format!("error: {error}\n{}", error.trace())
}
