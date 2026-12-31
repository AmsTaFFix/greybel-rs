use greybel_type_analyzer::{Analyzer, Dialect};

use crate::support::documents::load;
use crate::support::uri;

fn reports(files: &[(&str, &str)], path: &str) -> Vec<String> {
    let workspace = load(Dialect::GreyScript, files);

    Analyzer::new(&workspace)
        .diagnostics(&uri(path))
        .into_iter()
        .map(|diagnostic| {
            format!(
                "{} {}: {}",
                diagnostic.kind.code(),
                diagnostic.range.start.line,
                diagnostic.message
            )
        })
        .collect()
}

const MIXED_MESSAGE: &str = "\"/lib.src\" is loaded with both import_code and #include_once (/main.src:1, /main.src:2); \
                             load it with one of them.";

const NESTED_MESSAGE: &str = "\"/lib.src\" is loaded with #include_once more than once (/main.src:1, /main.src:3), so \
                              each #include_once of it must be at the top level of its file, not in a function or \
                              block: /main.src:3.";

const BLOCK_MESSAGE: &str = "Grey Hack inserts the file here: its code runs each time this block runs, and in a \
                             function its names are locals of the function.";

#[test]
fn should_see_the_globals_of_a_file_that_a_module_loads_with_import_code_in_the_main_program() {
    let files = [
        ("/main.src", "#import m from \"m.src\"\nprint LIBV\nm.f"),
        (
            "/m.src",
            "import_code(\"lib.src\")\nf = function\n\tprint LIBV\nend function\nmodule.exports = {\"f\": @f}",
        ),
        ("/lib.src", "LIBV = 1"),
    ];

    assert_eq!(reports(&files, "/main.src"), Vec::<String>::new());
    assert_eq!(reports(&files, "/m.src"), Vec::<String>::new());
}

#[test]
fn should_see_a_file_that_two_modules_load_with_import_code_in_both() {
    let files = [
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\nprint a + b",
        ),
        ("/a.src", "import_code(\"lib.src\")\nmodule.exports = LIBV"),
        ("/b.src", "import_code(\"lib.src\")\nmodule.exports = LIBV"),
        ("/lib.src", "LIBV = 1"),
    ];

    assert_eq!(reports(&files, "/b.src"), Vec::<String>::new());
}

#[test]
fn should_report_export_in_a_file_that_a_module_loads_with_import_code() {
    let files = [
        ("/main.src", "#import m from \"m.src\"\nprint m"),
        ("/m.src", "import_code(\"lib.src\")\nmodule.exports = 1"),
        ("/lib.src", "export LIBV = 1"),
    ];

    assert_eq!(
        reports(&files, "/lib.src"),
        [
            "export-outside-module 1: \"export\" only works in a module loaded with #import; here it runs in the main \
             program, which has no \"module\"."
        ]
    );
}

#[test]
fn should_warn_about_import_code_in_a_function_of_the_main_program() {
    let files = [
        (
            "/main.src",
            "f = function\n\timport_code(\"lib.src\")\n\treturn LIBV\nend function\nprint f",
        ),
        ("/lib.src", "LIBV = 1"),
    ];

    assert_eq!(
        reports(&files, "/main.src"),
        [format!("import-code-in-block 2: {BLOCK_MESSAGE}")]
    );
}

#[test]
fn should_warn_about_a_nested_import_code_after_code() {
    let files = [
        ("/main.src", "import_code(\"a.src\")\nprint A + B"),
        ("/a.src", "A = 1\nimport_code(\"b.src\")"),
        ("/b.src", "B = 1"),
    ];

    assert_eq!(
        reports(&files, "/a.src"),
        [
            "misplaced-import-code 2: Place this \"import_code\" at the start of the file; the build moves it to the \
             entry file before this file's code."
        ]
    );
}

#[test]
fn should_include_a_file_loaded_with_a_single_include_once_in_a_function_like_include() {
    let source = "f = function\n\t#include_once \"lib.src\"\n\treturn LIBV\nend function\nprint f\nprint LIBV";
    let include_once = reports(
        &[("/main.src", source), ("/lib.src", "LIBV = 1")],
        "/main.src",
    );
    let include = reports(
        &[
            ("/main.src", &source.replace("#include_once", "#include")),
            ("/lib.src", "LIBV = 1"),
        ],
        "/main.src",
    );

    assert_eq!(include_once, include);
    assert!(
        include_once
            .iter()
            .all(|report| !report.starts_with("misplaced-include-once")),
        "{include_once:?}"
    );
}

#[test]
fn should_see_a_file_that_two_modules_include_once_in_the_main_program() {
    let files = [
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\nprint a + b + UTIL",
        ),
        (
            "/a.src",
            "#include_once \"util.src\"\nmodule.exports = UTIL",
        ),
        (
            "/b.src",
            "#include_once \"util.src\"\nmodule.exports = UTIL",
        ),
        ("/util.src", "UTIL = 1"),
    ];

    assert_eq!(reports(&files, "/main.src"), Vec::<String>::new());
    assert_eq!(reports(&files, "/b.src"), Vec::<String>::new());
}

#[test]
fn should_report_include_once_twice_with_a_use_in_a_function() {
    let files = [
        (
            "/main.src",
            "#include_once \"lib.src\"\nf = function\n\t#include_once \"lib.src\"\nend function",
        ),
        ("/lib.src", "LIBV = 1"),
    ];

    assert_eq!(
        reports(&files, "/main.src"),
        [
            format!("misplaced-include-once 1: {NESTED_MESSAGE}"),
            format!("misplaced-include-once 3: {NESTED_MESSAGE}")
        ]
    );
}

#[test]
fn should_report_a_file_loaded_with_import_code_and_include_once() {
    let files = [
        (
            "/main.src",
            "import_code(\"lib.src\")\n#include_once \"lib.src\"",
        ),
        ("/lib.src", "LIBV = 1"),
    ];

    assert_eq!(
        reports(&files, "/main.src"),
        [
            format!("mixed-once-load 1: {MIXED_MESSAGE}"),
            format!("mixed-once-load 2: {MIXED_MESSAGE}")
        ]
    );
}

#[test]
fn should_report_a_cycle_through_include_once() {
    let files = [
        ("/main.src", "#include_once \"a.src\""),
        ("/a.src", "#include_once \"main.src\""),
    ];

    assert_eq!(
        reports(&files, "/main.src"),
        ["cyclic-import 1: Cyclic import: /main.src -> /a.src -> /main.src."]
    );
}

#[test]
fn should_share_the_types_of_an_include_once_file_like_an_include() {
    let files = [
        (
            "/main.src",
            "#include_once \"types.src\"\ntype Point = string\n// @type {Point}\np = \"a\"",
        ),
        ("/types.src", "type Point = number"),
    ];

    assert!(
        reports(&files, "/main.src")
            .iter()
            .any(|report| report.starts_with("duplicate-declaration 2: ")),
        "{:?}",
        reports(&files, "/main.src")
    );
}
