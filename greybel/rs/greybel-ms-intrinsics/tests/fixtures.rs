use greybel_interpreter::{InterpreterOptions, RuntimeErrorKind};
use greybel_ms_intrinsics::{API, IntrinsicError};
use greybel_test_support::interpreter::{
    create_constant_clock, create_interpreter_with_api, extract_runtime_error, run_to_end,
};

use crate::support::run;

#[test]
fn should_run_every_script_fixture() {
    insta::glob!("fixtures/scripts/*.ms", |path| {
        let code = std::fs::read_to_string(path).expect("fixture");
        let printed_output = run(&code);
        insta::assert_snapshot!(printed_output);
    });
}

#[test]
fn should_fail_to_sort_by_a_key_through_a_reference_loop() {
    let code = "loop = {}\nloop.__isa = loop\n[loop, loop].sort(\"k\")";
    let (mut interpreter, _) =
        create_interpreter_with_api(code, InterpreterOptions::new(create_constant_clock()), API);
    let error = extract_runtime_error(run_to_end(&mut interpreter).expect_err("the sort fails"));

    assert_eq!(error.kind, RuntimeErrorKind::IsaDepthLimit);
}

#[test]
fn should_type_the_intrinsics_errors() {
    let (mut interpreter, _) = create_interpreter_with_api(
        "[1, 2].remove(5)",
        InterpreterOptions::new(create_constant_clock()),
        API,
    );
    let error =
        extract_runtime_error(run_to_end(&mut interpreter).expect_err("remove out of range fails"));

    assert_eq!(
        error.native::<IntrinsicError>(),
        Some(&IntrinsicError::IndexOutOfRange {
            index: 5,
            min: 0,
            max: 1
        })
    );
    assert_eq!(
        error.to_string(),
        "Index Error: index (5) out of range (0 to 1)"
    );
}
