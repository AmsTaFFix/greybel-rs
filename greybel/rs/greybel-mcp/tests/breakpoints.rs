use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_use_runtime_resolution_for_module_and_multiline_statements() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-breakpoints-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the project folder");
    std::fs::write(
        folder.join("main.src"),
        "import_code(\"lib.src\")\nprint(double(4))",
    )
    .expect("writes the entry");
    std::fs::write(
        folder.join("lib.src"),
        "double = function(n)\n  value = n *\n    2\n  // return the value\n  return value\nend function",
    )
    .expect("writes the import");

    let entry = folder.join("main.src").display().to_string();
    let library = folder.join("lib.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "path": entry,
                    "breakpoints": [
                        { "path": library, "line": 2 },
                        { "path": library, "line": 3 },
                        { "path": library, "line": 4 },
                        { "path": library, "line": 99 }
                    ]
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("Stop 1 at ") && text.contains("lib.src:2:"),
            "{text}"
        );
        assert!(
            text.contains("Stop 2 at ") && text.contains("lib.src:5:"),
            "{text}"
        );
        assert!(!text.contains("lib.src:3 can't stop"), "{text}");
        assert!(!text.contains("lib.src:4 can't stop"), "{text}");
        assert!(text.contains("lib.src:99 can't stop:"), "{text}");
        assert!(text.contains("lib.src:4 stops at line 5."), "{text}");
        assert!(text.contains("Calls: double ("), "{text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_report_variables_and_watch_values_at_each_stop() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "f = function(a)\n  b = a * 2\n  return b\nend function\nfor i in range(1,3)\n  x = f(i)\nend for\nprint(x)",
                    "breakpoints": [{ "line": 3 }, { "line": 6, "hit_condition": "often" }],
                    "watch": ["a + 100"],
                    "max_stops": 2,
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with("Breakpoint code.src:6 can't stop: "),
            "{text}"
        );
        assert!(
            text.contains("\nStop 1 at code.src:3:3 (breakpoint).\n  Calls: "),
            "{text}"
        );
        assert!(
            text.contains(
                "  Locals:\n    a = 1 (number)\n    b = 2 (number)\n  watch a + 100 = 101"
            ),
            "{text}"
        );
        assert!(text.contains("    a = 2 (number)"), "{text}");
        assert!(
            text.contains(
                "The breakpoints were removed after stop 2.\n\nThe program completed.\n\nTerminal:\n6"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_report_only_watch_values_on_request() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "value = 41\nother = 99\ndebugger\nprint(value + 1)",
                    "watch": ["value + 1"],
                    "locals": false,
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("watch value + 1 = 42"), "{text}");
        assert!(!text.contains("Locals:"), "{text}");
        assert!(!text.contains("other = 99"), "{text}");
    });
}

#[test]
fn should_show_a_breakpoint_condition_error_with_its_stop() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "f = function\n  y = 1\n  return y\nend function\nprint(f)",
                    "breakpoints": [{ "line": 3, "condition": "x == 128" }]
                }),
            )
            .await;

        assert!(!is_error, "{text}");

        let stop = text.find("Stop 1 at ").expect("a stop");
        let failure = text
            .find("The breakpoint condition `x == 128` failed:")
            .expect("the failure");
        let completion = text.find("The program completed").unwrap_or(text.len());

        assert!(stop < failure && failure < completion, "{text}");
    });
}
