use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::{TranspileOptions, Transpiler};

fn build(files: &[(&str, &str)]) -> Result<String, String> {
    let mut provider = MemoryProvider::new();

    for &(path, content) in files {
        provider.insert(&format!("/project/{path}"), content);
    }

    let options = TranspileOptions {
        dialect: Dialect::GreyScript,
        ..TranspileOptions::default()
    };
    let outputs = Transpiler::new(&options)
        .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
        .map_err(|error| error.to_string())?;

    Ok(outputs
        .iter()
        .map(|output| format!("== {}\n{}", output.target.slash_label(), output.code))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn entry_code(files: &[(&str, &str)]) -> String {
    let output = build(files).expect("a build");
    let entry = output
        .split("== ")
        .find(|part| part.starts_with("/project/main.src"))
        .expect("the entry output");

    entry["/project/main.src\n".len()..].trim_end().to_owned()
}

fn program_code(entry: &str) -> &str {
    entry
        .rsplit_once("end function\n")
        .map_or(entry, |(_, program)| program)
}

#[test]
fn should_run_a_file_that_a_module_loads_with_import_code_at_program_start() {
    let entry = entry_code(&[
        (
            "main.src",
            "#import m from \"m.src\"\nprint \"main \" + LIBV\nm.f",
        ),
        (
            "m.src",
            "import_code(\"lib.src\")\nf = function\n\tprint \"f \" + LIBV\nend function\nmodule.exports = {\"f\": @f}",
        ),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        program_code(&entry),
        "import_code(\"/project/lib.src\")\nm = __REQUIRE(\"B\")\nprint(\"main \"+LIBV)\nm.f",
        "{entry}"
    );
}

#[test]
fn should_run_a_file_that_two_modules_load_once() {
    let entry = entry_code(&[
        (
            "main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"",
        ),
        ("a.src", "import_code(\"lib.src\")\nmodule.exports = LIBV"),
        ("b.src", "import_code(\"lib.src\")\nmodule.exports = LIBV"),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(entry.matches("import_code(").count(), 1, "{entry}");
    assert!(
        program_code(&entry).starts_with("import_code(\"/project/lib.src\")\n"),
        "{entry}"
    );
}

#[test]
fn should_run_a_nested_import_code_before_the_file_that_loads_it() {
    let output = build(&[
        ("main.src", "import_code(\"a.src\")\nimport_code(\"b.src\")"),
        ("a.src", "import_code(\"b.src\")\nA = 1"),
        ("b.src", "B = 1"),
    ])
    .expect("a build");

    assert_eq!(
        output,
        "== /project/main.src\nimport_code(\"/project/b.src\")\nimport_code(\"/project/a.src\")\n\n== \
         /project/b.src\nB=1\n== /project/a.src\n\nA=1"
    );
}

#[test]
fn should_keep_an_import_code_of_an_included_file_where_the_include_stands() {
    let entry = entry_code(&[
        ("main.src", "#include \"part.src\"\nprint LIBV"),
        ("part.src", "import_code(\"lib.src\")\nprint \"part\""),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        entry,
        "import_code(\"/project/lib.src\")\nprint(\"part\")\n\nprint(LIBV)"
    );
}

#[test]
fn should_keep_an_import_code_in_a_function_of_the_entry_in_the_function() {
    let entry = entry_code(&[
        (
            "main.src",
            "f = function\n\timport_code(\"lib.src\")\nend function\nif 1 then\n\timport_code(\"lib2.src\")\nend if",
        ),
        ("lib.src", "LIBV = 1"),
        ("lib2.src", "L2 = 1"),
    ]);

    assert_eq!(
        entry,
        "f=function\nimport_code(\"/project/lib.src\")\nend function\nif 1 then\nimport_code(\"/project/lib2.src\")\nend \
         if"
    );
}

#[test]
fn should_write_the_code_of_a_file_included_once_from_two_modules_once_at_program_start() {
    let output = build(&[
        (
            "main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\nprint UTIL",
        ),
        ("a.src", "#include_once \"util.src\"\nmodule.exports = UTIL"),
        ("b.src", "#include_once \"util.src\"\nmodule.exports = UTIL"),
        ("util.src", "UTIL = 1"),
    ])
    .expect("a build");

    assert_eq!(output.matches("UTIL=1").count(), 1, "{output}");
    assert!(!output.contains("== /project/util.src"), "{output}");
    assert!(
        program_code(&output).starts_with("UTIL=1\na = __REQUIRE("),
        "{output}"
    );
}

#[test]
fn should_include_a_file_loaded_with_a_single_include_once_where_it_stands() {
    let entry = entry_code(&[
        (
            "main.src",
            "f = function\n\t#include_once \"lib.src\"\n\treturn LIBV\nend function\nprint f",
        ),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        entry,
        "f=function\nLIBV=1\n\nreturn LIBV\nend function\nprint(f)"
    );
}

#[test]
fn should_write_a_file_included_once_twice_in_the_entry_at_its_first_include() {
    let entry = entry_code(&[
        (
            "main.src",
            "#include_once \"lib.src\"\nprint 1\n#include_once \"lib.src\"\nprint LIBV",
        ),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(entry, "LIBV=1\n\nprint(1)\n\nprint(LIBV)");
}

#[test]
fn should_refuse_include_once_twice_with_a_use_in_a_function() {
    let error = build(&[
        (
            "main.src",
            "#include_once \"lib.src\"\nf = function\n\t#include_once \"lib.src\"\nend function",
        ),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        error,
        Err(
            "\"/project/lib.src\" is loaded with #include_once more than once (/project/main.src:1, \
             /project/main.src:3), so each #include_once of it must be at the top level of its file, not in a \
             function or block: /project/main.src:3."
                .to_owned()
        )
    );
}

#[test]
fn should_refuse_a_file_loaded_with_import_code_and_include_once() {
    let error = build(&[
        (
            "main.src",
            "import_code(\"lib.src\")\n#include_once \"lib.src\"",
        ),
        ("lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        error,
        Err(
            "\"/project/lib.src\" is loaded with both import_code and #include_once (/project/main.src:1, \
             /project/main.src:2); load it with one of them."
                .to_owned()
        )
    );
}

#[test]
fn should_refuse_a_cycle_through_include_once() {
    let error = build(&[
        ("main.src", "#include_once \"a.src\""),
        ("a.src", "#include_once \"main.src\""),
    ]);

    assert_eq!(
        error,
        Err("Circular dependency from /project/a.src to /project/main.src.".to_owned())
    );
}

#[test]
fn should_refuse_export_in_a_file_that_a_module_includes_once_with_others() {
    let error = build(&[
        (
            "main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"",
        ),
        ("a.src", "#include_once \"util.src\""),
        ("b.src", "#include_once \"util.src\""),
        ("util.src", "export UTIL = 1"),
    ]);

    assert!(
        error
            .as_ref()
            .is_err_and(|error| error.starts_with("/project/util.src:1:1: `export` only works")),
        "{error:?}"
    );
}
