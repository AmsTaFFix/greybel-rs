use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::support::{Client, create_options, run};

pub const DOOM: &str = concat!(env!("EXAMPLES"), "/doom");

pub const CASES: &str = concat!(env!("EXAMPLES"), "/doom/tests/cases.json");

pub const PACK_MODULE: &str = "src/art/pack.src";

const SCENARIO: &str = "scenario.src";

/// Makes each selected case's relative paths absolute.
pub fn read_cases(path: &str, is_selected: fn(&Value) -> bool) -> Vec<Value> {
    let folder = Path::new(path)
        .parent()
        .expect("the cases file has a folder");
    let mut cases = read_all_cases(path);

    cases.retain(is_selected);

    for case in &mut cases {
        for field in ["path", "screenshot_path"] {
            if let Some(relative) = case[field].as_str() {
                case[field] = Value::from(folder.join(relative).display().to_string());
            }
        }
    }

    cases
}

pub fn read_all_cases(path: &str) -> Vec<Value> {
    let mut cases: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the cases file reads"))
            .expect("JSON");

    std::mem::take(cases["cases"].as_array_mut().expect("cases"))
}

pub fn is_menu_case(case: &Value) -> bool {
    case["path"] != SCENARIO
}

pub fn is_movement_case(case: &Value) -> bool {
    case["path"] == SCENARIO && ["walk", "door"].contains(&scenario_of(case))
}

pub fn is_combat_case(case: &Value) -> bool {
    case["path"] == SCENARIO && ["shoot", "pickup", "death"].contains(&scenario_of(case))
}

fn scenario_of(case: &Value) -> &str {
    case["params"][0].as_str().unwrap_or_default()
}

pub fn copy_folder(source: &Path, target: &Path) {
    std::fs::create_dir_all(target).expect("creates the folder");

    for entry in std::fs::read_dir(source).expect("lists the folder") {
        let entry = entry.expect("lists the folder");
        let path = entry.path();
        let destination = target.join(entry.file_name());

        if path.is_dir() {
            copy_folder(&path, &destination);
        } else {
            std::fs::copy(&path, &destination).expect("copies the file");
        }
    }
}

pub fn list_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for entry in std::fs::read_dir(folder).expect("lists the folder") {
        let path = entry.expect("lists the folder").path();

        if path.is_dir() {
            files.extend(list_files(&path));
        } else {
            files.push(path);
        }
    }

    files
}

pub fn assert_cases_pass(cases: &[Value]) {
    let count = cases.len();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call("run_tests", json!({ "project": DOOM, "cases": cases }))
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with(&format!("{count} of {count} cases passed.")),
            "{text}"
        );
        assert!(!text.contains("doesn't match"), "{text}");
    });
}
