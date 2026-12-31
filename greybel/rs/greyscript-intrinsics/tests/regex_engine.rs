#![cfg(feature = "dotnet-regex")]

use greyscript_intrinsics::regex::{HostRegexEngine, NativeRegexEngine};

use crate::support::regex::{REGEX_CALLS, run};

#[test]
fn should_run_the_intrinsics_on_the_default_engine() {
    let code = REGEX_CALLS;
    let printed_output = run(None, code);

    assert_eq!(printed_output, ["3", "0", "Hlelo"]);
}

#[test]
fn should_run_the_intrinsics_on_the_vms_engine() {
    let engine = HostRegexEngine::new(NativeRegexEngine::default());
    let printed_output = run(Some(engine), REGEX_CALLS);

    assert_eq!(printed_output, ["2", "0", "Hlelo"]);
}

#[test]
fn should_report_native_lookbehind_limit() {
    let engine = HostRegexEngine::new(NativeRegexEngine::default());
    let output = run(Some(engine), r#"print "abbbcd".is_match("(?<=a(?>b*)c)d")"#);

    assert!(output[0].contains("Variable length lookbehinds with fancy features"));
}
