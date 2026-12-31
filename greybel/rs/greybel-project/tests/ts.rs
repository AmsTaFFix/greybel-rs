//! Set `UPDATE_TS=1` to regenerate the files.

use greybel_test_support::definition::protocols::create_typescript;
use serde_json::{Value, json};

use crate::support::ts::{ProjectCase, read_case};

#[test]
fn should_describe_the_manifest_cases_of_the_typescript_package() {
    let cases: Vec<Value> = ProjectCase::create_cases()
        .into_iter()
        .map(|case| {
            let result = read_case(&case);

            json!({
                "name": case.name,
                "files": case.files,
                "profile": case.profile,
                "result": result,
            })
        })
        .collect();

    create_typescript("greybel-project").assert_up_to_date(
        "test/manifest-cases.json",
        format!(
            "{}\n",
            serde_json::to_string_pretty(&cases).expect("JSON serializes")
        ),
    );
}
