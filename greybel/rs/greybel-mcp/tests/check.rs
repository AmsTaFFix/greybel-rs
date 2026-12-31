use serde_json::json;

use crate::support::code::{
    MODULE_ENTRY, MODULE_LIBRARY, NESTED_PROJECT_FILES, create_project_from_files,
};
use crate::support::{Client, create_options, run};

#[test]
fn should_resolve_absolute_imports_from_the_project_folder() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-check-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("src")).expect("creates the source folder");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{ "entries": ["src/main.src"] }"#,
    )
    .expect("writes the manifest");
    std::fs::write(
        folder.join("src/main.src"),
        "import_code(\"/src/lib.src\")\nprint(double(4))",
    )
    .expect("writes the entry");
    std::fs::write(
        folder.join("src/lib.src"),
        "double = function(n)\n  return n * 2\nend function",
    )
    .expect("writes the import");

    let entry = folder.join("src/main.src").display().to_string();
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path_result = client.call("check", json!({ "path": entry })).await;
        let project_result = client
            .call(
                "check",
                json!({ "project": project, "entry": "src/main.src" }),
            )
            .await;

        assert_eq!(path_result, ("No problems found.".to_owned(), false));
        assert_eq!(project_result, ("No problems found.".to_owned(), false));
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_a_module_within_the_programs_that_import_it() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-check-program-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("src")).expect("creates the source folder");
    std::fs::write(
        folder.join("greybel.json"),
        r#"{ "entries": ["src/main.src"] }"#,
    )
    .expect("writes the manifest");
    std::fs::write(
        folder.join("src/main.src"),
        "DATA = {}\nimport_code(\"/src/data.src\")\nimport_code(\"/src/draw.src\")\ndraw",
    )
    .expect("writes the entry");
    std::fs::write(folder.join("src/data.src"), "DATA.colors = [1, 2]").expect("writes the data");
    std::fs::write(
        folder.join("src/draw.src"),
        "draw = function\n  print(DATA.colors.len + missing)\nend function",
    )
    .expect("writes the import");
    std::fs::write(folder.join("src/other.src"), "x = 1").expect("writes another program");

    let draw = folder.join("src/draw.src").display().to_string();
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (draw_problems, _) = client.call("check", json!({ "path": draw })).await;
        let project_result = client.call("check", json!({ "project": project })).await;

        assert!(!draw_problems.contains("DATA"), "{draw_problems}");
        assert!(!draw_problems.contains("colors"), "{draw_problems}");
        assert!(draw_problems.contains("\"missing\""), "{draw_problems}");
        assert!(!draw_problems.contains("when run from"), "{draw_problems}");
        assert!(
            project_result.0.contains("draw.src:2:"),
            "{project_result:?}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_code_for_problems() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (problems, _) = client
            .call("check", json!({ "code": "x = 1\nif x then" }))
            .await;
        let (no_problems_text, _) = client.call("check", json!({ "code": "x = 1" })).await;
        let (error, is_error) = client.call("check", json!({})).await;

        assert!(problems.starts_with("code.src:2:"), "{problems}");
        assert!(problems.contains(": error: "), "{problems}");
        assert_eq!(no_problems_text, "No problems found.");
        assert!(is_error, "{error}");
    });
}

#[test]
fn should_check_with_the_project_build_variables_and_list_them() {
    let folder = crate::support::code::create_project_from_files(
        "envar",
        &[
            ("greybel.json", "{}"),
            (".env", "DEBUG=1\n"),
            (
                "main.src",
                "#if DEBUG\ndebug_value = 1\n#endif\nprint debug_value\nprint #envar MISSING\n",
            ),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, _) = client
            .call(
                "check",
                json!({ "path": folder.join("main.src").display().to_string() }),
            )
            .await;

        assert!(!text.contains("unresolved"), "{text}");
        assert!(
            text.contains(
                "The project doesn't set `MISSING`. Set it in `build.variables.values` of greybel.json, as in \
                 `\"variables\": {\"values\": {\"MISSING\": \"1\"}}`, or as a `MISSING=1` line in a file of \
                 `build.variables.files` (default `.env`)."
            ),
            "{text}"
        );
        assert!(
            text.ends_with("Environment (build values of #envar and #if): DEBUG = \"1\"."),
            "{text}"
        );
    });
}

#[test]
fn should_count_hints_without_a_hint_list() {
    let folder = crate::support::code::create_project_from_files(
        "hints",
        &[
            ("greybel.json", "{}"),
            ("main.src", "lines = 1\n#include \"src/a.src\"\nprint f\n"),
            (
                "src/a.src",
                "f = function\n  lines = 2\n  return lines\nend function\n",
            ),
        ],
    );
    let path = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (summary, _) = client.call("check", json!({ "path": path })).await;
        let (hint_list, _) = client
            .call("check", json!({ "path": path, "hints": true }))
            .await;

        assert!(
            summary.starts_with("No problems found.\n1 hints omitted"),
            "{summary}"
        );
        assert!(
            hint_list.contains("hint: \"lines\" shadows the variable from"),
            "{hint_list}"
        );
    });
}

#[test]
fn should_not_report_diagnostics_in_greybel_libraries() {
    let folder = crate::support::code::create_project_from_files(
        "library-diagnostics",
        &[
            (
                "greybel.json",
                r#"{"diagnostics": {"missing-let": "warning"}}"#,
            ),
            (
                "main.src",
                "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\n#import term from \"greybel:terminal\"\nvalue = greybel.init\nprint(value)",
            ),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, _) = client
            .call(
                "check",
                json!({ "path": folder.join("main.src").display().to_string() }),
            )
            .await;

        assert!(
            text.contains("main.src:4:1: warning: \"value\" is assigned without"),
            "{text}"
        );
        assert!(!text.contains("greybel:"), "{text}");
    });
}

#[test]
fn should_report_a_module_top_level_name_read_from_a_nested_function() {
    let folder = create_project_from_files(
        "module-scope",
        &[
            ("greybel.json", r#"{ "entries": ["main.src"] }"#),
            ("main.src", MODULE_ENTRY),
            ("lib.src", MODULE_LIBRARY),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, _) = client
            .call(
                "check",
                json!({ "path": folder.join("lib.src").display().to_string() }),
            )
            .await;

        assert!(text.contains("lib.src:4:"), "{text}");
        assert!(text.contains(": error: "), "{text}");
        assert!(
            text.contains("\"label\" is a top-level name of this module; Greybel wraps every imported module in a function"),
            "{text}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

const EXPORT_IN_ENTRY: &str =
    "export result = function()\n\treturn 42\nend function\nprint(result)";

const EXPORT_MESSAGE: &str = "only works in a module loaded with";

#[test]
fn should_refuse_export_in_an_entry_file_in_check_build_and_run() {
    let folder = create_project_from_files(
        "export-in-entry",
        &[
            ("greybel.json", r#"{ "entries": ["entry.src"] }"#),
            ("entry.src", EXPORT_IN_ENTRY),
        ],
    );
    let entry = folder.join("entry.src").display().to_string();
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (path_text, _) = client.call("check", json!({ "path": entry })).await;
        let (project_text, _) = client
            .call("check", json!({ "project": project, "entry": "entry.src" }))
            .await;
        let (code_text, _) = client
            .call("check", json!({ "code": EXPORT_IN_ENTRY }))
            .await;

        for text in [&path_text, &project_text, &code_text] {
            assert!(
                text.contains(":1:1: error: \"export\" only works in a module loaded with #import"),
                "{text}"
            );
        }

        let (build_text, is_build_error) = client.call("build", json!({ "path": entry })).await;

        assert!(is_build_error, "{build_text}");
        assert!(
            build_text
                .contains("entry.src:1:1: `export` only works in a module loaded with `#import`"),
            "{build_text}"
        );

        let (run_text, is_run_error) = client.call("run", json!({ "path": entry })).await;

        assert!(is_run_error, "{run_text}");
        assert!(
            run_text
                .contains("entry.src:1:1: `export` only works in a module loaded with `#import`"),
            "{run_text}"
        );
        assert!(!run_text.contains("Undefined Identifier"), "{run_text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_report_export_in_an_entry_that_another_entry_imports() {
    let folder = create_project_from_files(
        "export-in-imported-entry",
        &[
            ("greybel.json", r#"{ "entries": ["main.src", "tool.src"] }"#),
            (
                "main.src",
                "#import tool from \"tool.src\"\nprint(tool.result)",
            ),
            ("tool.src", "export result = 42\nprint(result)"),
        ],
    );
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;

        for entry in ["main.src", "tool.src"] {
            let (text, _) = client
                .call("check", json!({ "project": project, "entry": entry }))
                .await;

            assert!(
                text.contains(&format!(
                    "tool.src:1:1: error: \"export\" {EXPORT_MESSAGE} #import"
                )) && text.trim_end().ends_with("tool.src)")
                    && text.contains("(when run from "),
                "{entry}: {text}"
            );
        }
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_build_and_run_files_loaded_once_from_modules_in_the_main_program() {
    let folder = create_project_from_files(
        "once-loads",
        &[
            ("greybel.json", r#"{ "entries": ["main.src"] }"#),
            (
                "main.src",
                "#import a from \"a.src\"\n#import b from \"b.src\"\nprint(\"sum \" + (a + b + LIBV + UTIL))",
            ),
            (
                "a.src",
                "import_code(\"lib.src\")\n#include_once \"util.src\"\nmodule.exports = LIBV",
            ),
            (
                "b.src",
                "import_code(\"lib.src\")\n#include_once \"util.src\"\nmodule.exports = UTIL",
            ),
            ("lib.src", "LIBV = 1\nprint(\"lib\")"),
            ("util.src", "UTIL = 2\nprint(\"util\")"),
        ],
    );
    let entry = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (check_text, _) = client.call("check", json!({ "path": entry })).await;

        assert!(check_text.starts_with("No problems found."), "{check_text}");

        let (build_text, is_build_error) = client.call("build", json!({ "path": entry })).await;

        let main = build_text
            .split("--- main.src")
            .nth(1)
            .and_then(|text| text.split("\n--- ").next())
            .unwrap_or_default();

        assert!(!is_build_error, "{build_text}");
        assert_eq!(main.matches("import_code(\"").count(), 1, "{main}");
        assert_eq!(main.matches("UTIL=2").count(), 1, "{main}");
        assert!(
            build_text.contains("/lib.src\")\nUTIL=2\nprint(\"util\")\na = __REQUIRE("),
            "{build_text}"
        );

        let (run_text, is_run_error) = client.call("run", json!({ "path": entry })).await;

        assert!(!is_run_error, "{run_text}");
        assert!(run_text.contains("lib\nutil\nsum 6"), "{run_text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_refuse_a_file_loaded_with_import_code_and_include_once_in_check_build_and_run() {
    let folder = create_project_from_files(
        "mixed-once-load",
        &[
            ("greybel.json", r#"{ "entries": ["main.src"] }"#),
            (
                "main.src",
                "import_code(\"lib.src\")\n#include_once \"lib.src\"",
            ),
            ("lib.src", "LIBV = 1"),
        ],
    );
    let entry = folder.join("main.src").display().to_string();
    let message = "is loaded with both import_code and #include_once";

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (check_text, _) = client.call("check", json!({ "path": entry })).await;

        assert!(
            check_text.contains(":1:1: error: \"") && check_text.contains(message),
            "{check_text}"
        );

        let (build_text, is_build_error) = client.call("build", json!({ "path": entry })).await;

        assert!(
            is_build_error && build_text.contains(message),
            "{build_text}"
        );

        let (run_text, is_run_error) = client.call("run", json!({ "path": entry })).await;

        assert!(is_run_error && run_text.contains(message), "{run_text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_a_file_without_the_programs_of_a_nested_project() {
    let mut files = NESTED_PROJECT_FILES;

    files[1].1 = "TABLE = {\"name\": NAME}\n";
    files[2].1 = "NAME = \"outer\"\nimport_code(\"/src/lib/table.src\")\nprint(TABLE.name)\n";

    let folder = create_project_from_files("check-nested", &files);
    let table = folder.join("src/lib/table.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client.call("check", json!({ "path": table })).await;

        assert_eq!(result, ("No problems found.".to_owned(), false));
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_check_a_module_that_no_entry_imports_as_a_module_and_an_entry_as_the_program() {
    let folder = create_project_from_files(
        "check-unimported-module",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/main.src", "export label = \"main\"\nprint label\n"),
            (
                "src/potion.src",
                "#import util from \"util.src\"\nexport coat = function(owner)\n  return util.wrap(owner)\nend function\n",
            ),
            (
                "src/util.src",
                "export wrap = function(value)\n  return \"[\" + value + \"]\"\nend function\n",
            ),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = |file: &str| folder.join(file).display().to_string();
        let (module_text, _) = client
            .call("check", json!({ "path": path("src/potion.src") }))
            .await;
        let (entry_text, _) = client
            .call("check", json!({ "path": path("src/main.src") }))
            .await;

        assert!(
            module_text.starts_with("No problems found."),
            "{module_text}"
        );
        assert!(
            entry_text.contains(
                "main.src:1:1: error: \"export\" only works in a module loaded with #import"
            ),
            "{entry_text}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}
