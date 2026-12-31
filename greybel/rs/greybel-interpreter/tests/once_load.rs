use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_interpreter::{Interpreter, InterpreterOptions};
use greybel_test_support::interpreter::test_api::TEST_API;
use greybel_test_support::interpreter::{capture_stdout, create_constant_clock, run_to_end};

fn run(files: &[(&str, &str)]) -> String {
    let provider: MemoryProvider = files.iter().copied().collect();
    let (print_log, options) = capture_stdout(InterpreterOptions {
        dialect: Dialect::GreyScript,
        target: "/main.src".to_owned(),
        ..InterpreterOptions::new(create_constant_clock())
    });
    let mut interpreter = Interpreter::new(options, provider).with_api(TEST_API);
    let result = run_to_end(&mut interpreter);
    let mut lines: Vec<String> = print_log
        .borrow()
        .iter()
        .map(|line| line.trim_matches('"').to_owned())
        .collect();

    if let Err(error) = result {
        lines.push(format!("error: {error}"));
    }

    lines.join("\n")
}

#[test]
fn should_run_a_file_that_a_module_loads_with_import_code_at_program_start_in_the_main_program() {
    let output = run(&[
        (
            "/main.src",
            "print(\"main\")\n#import m from \"m.src\"\nprint(\"main \" + LIBV)\nm.f",
        ),
        (
            "/m.src",
            "import_code(\"lib.src\")\nf = function\n\tprint(\"f \" + LIBV)\nend function\nmodule.exports = {\"f\": @f}",
        ),
        ("/lib.src", "LIBV = 1\nprint(\"lib\")"),
    ]);

    assert_eq!(output, "lib\nmain\nmain 1\nf 1");
}

#[test]
fn should_run_a_file_that_two_modules_load_once_where_both_see_it() {
    let output = run(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\nprint(a + b)",
        ),
        ("/a.src", "import_code(\"lib.src\")\nmodule.exports = LIBV"),
        ("/b.src", "import_code(\"lib.src\")\nmodule.exports = LIBV"),
        ("/lib.src", "LIBV = 1\nprint(\"lib\")"),
    ]);

    assert_eq!(output, "lib\n2");
}

#[test]
fn should_run_a_nested_import_code_before_the_file_that_loads_it() {
    let output = run(&[
        (
            "/main.src",
            "import_code(\"a.src\")\nimport_code(\"b.src\")\nprint(\"main\")",
        ),
        ("/a.src", "print(\"a\")\nimport_code(\"b.src\")"),
        ("/b.src", "print(\"b\")"),
    ]);

    assert_eq!(output, "b\na\nmain");
}

#[test]
fn should_run_an_import_code_in_a_function_of_the_entry_at_each_call_with_its_locals() {
    let output = run(&[
        (
            "/main.src",
            "f = function\n\timport_code(\"lib.src\")\n\treturn LIBV\nend function\nprint(f)\nprint(f)\nprint(LIBV)",
        ),
        ("/lib.src", "LIBV = 1\nprint(\"lib\")"),
    ]);

    assert!(
        output.starts_with("lib\n1\nlib\n1\nerror: ")
            && output.contains("Undefined Identifier: 'LIBV'"),
        "{output}"
    );
}

#[test]
fn should_run_a_file_included_once_from_two_modules_once_in_the_main_program() {
    let output = run(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\nprint(a + b + UTIL)",
        ),
        (
            "/a.src",
            "#include_once \"util.src\"\nmodule.exports = UTIL",
        ),
        (
            "/b.src",
            "#include_once \"util.src\"\nmodule.exports = UTIL",
        ),
        ("/util.src", "UTIL = 1\nprint(\"util\")"),
    ]);

    assert_eq!(output, "util\n3");
}

#[test]
fn should_run_a_single_include_once_in_a_function_like_include() {
    let output = run(&[
        (
            "/main.src",
            "f = function\n\t#include_once \"lib.src\"\n\treturn LIBV\nend function\nprint(f)\nprint(f)",
        ),
        ("/lib.src", "LIBV = 1\nprint(\"lib\")"),
    ]);

    assert_eq!(output, "lib\n1\nlib\n1");
}

#[test]
fn should_refuse_include_once_twice_with_a_use_in_a_function() {
    let output = run(&[
        (
            "/main.src",
            "#include_once \"lib.src\"\nf = function\n\t#include_once \"lib.src\"\nend function",
        ),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        output,
        "error: \"/lib.src\" is loaded with #include_once more than once (/main.src:1, /main.src:3), so each \
         #include_once of it must be at the top level of its file, not in a function or block: /main.src:3."
    );
}

#[test]
fn should_refuse_a_file_loaded_with_import_code_and_include_once() {
    let output = run(&[
        (
            "/main.src",
            "import_code(\"lib.src\")\n#include_once \"lib.src\"",
        ),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        output,
        "error: \"/lib.src\" is loaded with both import_code and #include_once (/main.src:1, /main.src:2); load it \
         with one of them."
    );
}

#[test]
fn should_refuse_a_cycle_through_include_and_include_once() {
    for (directive, label) in [("#include", "include"), ("#include_once", "include once")] {
        let output = run(&[
            ("/main.src", &format!("{directive} \"a.src\"\nprint(1)")),
            ("/a.src", &format!("{directive} \"main.src\"")),
        ]);

        assert_eq!(
            output, "error: Circular dependency from /a.src to /main.src.",
            "{label}"
        );
    }
}
