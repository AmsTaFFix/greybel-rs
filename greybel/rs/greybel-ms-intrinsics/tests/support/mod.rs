#![allow(dead_code)]

use greybel_ms_intrinsics::API;
use greybel_test_support::interpreter::{
    create_constant_clock_options, create_interpreter_with_api, extract_runtime_error_from_result,
    format_error_report, run_to_end,
};
use mono_random::Random;

pub fn run(code: &str) -> String {
    let (interpreter, printed_output) =
        create_interpreter_with_api(code, create_constant_clock_options(), API);

    let mut interpreter = interpreter.with_host_data(Random::new(0));
    let error = extract_runtime_error_from_result(run_to_end(&mut interpreter));
    let mut snapshot = printed_output.borrow().join("\n");

    if let Some(error) = error {
        snapshot.push('\n');
        snapshot.push_str(&format_error_report(&error));
    }

    snapshot
}
