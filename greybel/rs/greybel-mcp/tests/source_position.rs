use greybel_documents::Uri;
use serde_json::json;

use crate::support::code::create_project_from_files;
use crate::support::{Client, create_options, run};

#[test]
fn should_name_the_source_line_of_a_built_line() {
    run(async {
        let folder = create_project_from_files(
            "source-position",
            &[
                (
                    "greybel.json",
                    r#"{ "entries": ["main.src"], "build": { "output": "out" } }"#,
                ),
                ("main.src", "#include \"lib.src\"\nprint(\"from main\")"),
                (
                    "lib.src",
                    "greet = function\n  print(\"from lib\")\nend function",
                ),
            ],
        );
        let mut client = Client::connect(create_options()).await;
        let output = folder.join("out");

        client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "output": output.display().to_string(), "installer": false }),
            )
            .await;

        let built_text = std::fs::read_to_string(output.join("main.src")).expect("the built file");
        let index = built_text
            .lines()
            .position(|line| line.contains("from lib"))
            .expect("the lib line");
        let line = u32::try_from(index).expect("a line number") + 1;
        let (local_text, _) = client
            .call(
                "source_position",
                json!({ "file": output.join("main.src").display().to_string(), "line": line }),
            )
            .await;
        let (in_game_text, _) = client
            .call(
                "source_position",
                json!({ "file": "/root/main.src", "line": line, "output": output.display().to_string() }),
            )
            .await;
        let (unknown_file_error, is_unknown_file_error) = client
            .call(
                "source_position",
                json!({ "file": "/root/other.src", "line": 1, "output": output.display().to_string() }),
            )
            .await;
        let (missing_map_error, is_missing_map_error) = client
            .call("source_position", json!({ "file": "/root/main.src", "line": 1, "output": folder.display().to_string() }))
            .await;
        let lib = Uri::file(&folder.join("lib.src").to_string_lossy()).label();

        assert_eq!(
            (local_text, in_game_text, unknown_file_error, is_unknown_file_error, missing_map_error, is_missing_map_error),
            (
                format!("Line {line} of main.src comes from {lib}:2.\n\n  print(\"from lib\")"),
                format!("Line {line} of main.src comes from {lib}:2.\n\n  print(\"from lib\")"),
                format!("The build in {} has no file /root/other.src; its files are main.src.", output.display()),
                true,
                "No `.greybel-source-maps.json` was found for /root/main.src: build with `build` and `output`, or give the build's `output` folder.".to_owned(),
                true
            )
        );
    });
}

#[test]
fn should_describe_entry_imports_and_lines_without_sources() {
    run(async {
        let folder = create_project_from_files(
            "source-position-split",
            &[
                ("greybel.json", r#"{ "entries": ["main.src"] }"#),
                ("main.src", "print 1\nprint 2"),
            ],
        );
        let mut client = Client::connect(create_options()).await;
        let output = folder.join("out");

        client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "output": output.display().to_string(), "installer": false, "split": { "active": true, "maxChars": 10 } }),
            )
            .await;

        let (entry, _) = client
            .call(
                "source_position",
                json!({ "file": "/root/main.src", "line": 1, "output": output.display().to_string() }),
            )
            .await;
        let (part, _) = client
            .call(
                "source_position",
                json!({ "file": "/root/main.1.src", "line": 1, "output": output.display().to_string() }),
            )
            .await;
        let (no_source_line, _) = client
            .call(
                "source_position",
                json!({ "file": "/root/main.1.src", "line": 99, "output": output.display().to_string() }),
            )
            .await;
        let main = Uri::file(&folder.join("main.src").to_string_lossy()).label();

        assert_eq!(entry, "Line 1 of main.src is a generated import of part 1.");
        assert_eq!(
            part,
            format!("Line 1 of main.1.src comes from {main}:1.\n\nprint 1")
        );
        assert_eq!(
            no_source_line,
            "Line 99 of main.1.src has no source line: Greybel generated it, such as an import header or a lowered syntax feature, or the file has fewer lines."
        );
    });
}

#[test]
fn should_skip_the_source_map_index_for_imports() {
    assert!(greybel_builder::SourceMapIndex::is_index_file(
        "file:///home/me/out/.greybel-source-maps.json"
    ));
    assert!(!greybel_builder::SourceMapIndex::is_index_file(
        "file:///home/me/out/main.src"
    ));
}
