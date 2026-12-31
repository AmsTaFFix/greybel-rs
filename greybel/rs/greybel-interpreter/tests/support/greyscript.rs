use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_interpreter::{Interpreter, InterpreterOptions};
use greybel_test_support::editor::io::PrintLog;
use greybel_test_support::interpreter::capture_stdout;
use greybel_test_support::interpreter::test_api::TEST_API;

pub const MAIN: &str = "main";

pub fn create_interpreter(files: &[(&str, &str)]) -> (Interpreter<MemoryProvider>, PrintLog) {
    interpreter_with_environment(files, &[])
}

pub fn interpreter_with_environment(
    files: &[(&str, &str)],
    environment: &[(&str, &str)],
) -> (Interpreter<MemoryProvider>, PrintLog) {
    let (print_log, options) = capture_stdout(InterpreterOptions {
        dialect: Dialect::GreyScript,
        target: MAIN.to_owned(),
        environment: environment
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        ..InterpreterOptions::new(std::rc::Rc::new(
            duplex_scheduler::ManualClock::new_constant(),
        ))
    });
    let interpreter = Interpreter::new(options, files.iter().copied().collect::<MemoryProvider>())
        .with_api(TEST_API);

    (interpreter, print_log)
}
