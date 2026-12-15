//! Tests the `check` tool's diagnostics.

use serde_json::json;

use crate::support::{Client, options, run};

#[test]
fn should_check_code_for_problems() {
    run(async {
        let mut client = Client::connect(options()).await;

        let (problems, _) = client
            .call("check", json!({ "code": "x = 1\nif x then" }))
            .await;
        let (none, _) = client.call("check", json!({ "code": "x = 1" })).await;
        let (neither, failed) = client.call("check", json!({})).await;

        assert!(problems.starts_with("code.src:2:"), "{problems}");
        assert!(problems.contains(": error: "), "{problems}");
        assert_eq!(none, "No problems found.");
        assert!(failed, "{neither}");
    });
}

#[test]
fn should_report_problems_as_structured_content() {
    run(async {
        let mut client = Client::connect(options()).await;

        let (structured, failed) = client
            .call_structured("check", json!({ "code": "print(missing)\nif x then" }))
            .await;

        assert!(!failed, "{structured}");

        let problems = structured["problems"].as_array().expect("problems");
        let unresolved = &problems[0];

        assert_eq!(unresolved["code"], "unresolved-reference");
        assert_eq!(unresolved["name"], "missing");
        assert_eq!(unresolved["severity"], "error");
        assert_eq!(unresolved["path"], "code.src");
        assert_eq!(unresolved["range"]["start"]["line"], 1);
        assert_eq!(unresolved["range"]["start"]["character"], 7);
        assert!(
            problems
                .iter()
                .any(|problem| problem["code"] == "syntax-error"),
            "{problems:?}"
        );
    });
}

#[test]
fn should_keep_the_text_output_beside_structured_content() {
    run(async {
        let mut client = Client::connect(options()).await;

        let (text, _) = client
            .call("check", json!({ "code": "print(missing)\nif x then" }))
            .await;

        assert!(
            text.starts_with("code.src:1:7: error: Cannot find \"missing\"."),
            "{text}"
        );
    });
}

#[test]
fn should_report_no_structured_problems_for_clean_code() {
    run(async {
        let mut client = Client::connect(options()).await;

        let (structured, failed) = client
            .call_structured("check", json!({ "code": "x = 1" }))
            .await;

        assert!(!failed, "{structured}");
        assert_eq!(structured, json!({ "problems": [] }));
    });
}

#[test]
fn should_not_report_a_parameter_as_an_unresolved_reference() {
    run(async {
        let mut client = Client::connect(options()).await;
        let code = "f = function(missing)\n  print(missing)\nend function\nprint(other)";

        let (structured, failed) = client
            .call_structured("check", json!({ "code": code }))
            .await;

        assert!(!failed, "{structured}");

        let problems = structured["problems"].as_array().expect("problems");
        let unresolved: Vec<_> = problems
            .iter()
            .filter(|problem| problem["code"] == "unresolved-reference")
            .collect();

        assert_eq!(unresolved.len(), 1, "{problems:?}");
        assert_eq!(unresolved[0]["name"], "other");
    });
}
