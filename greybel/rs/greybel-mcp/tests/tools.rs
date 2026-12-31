use greybel_mcp::{ServerOptions, ToolSelection, Toolset};
use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_report_the_program_version() {
    run(async {
        let client = Client::connect(create_options()).await;

        assert_eq!(client.server_info["version"], "test-version");
    });
}

#[test]
fn should_list_the_game_tools_only_with_game_access() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut game_client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let names = client.list_tool_names().await;
        let game_names = game_client.list_tool_names().await;

        for name in [
            "api_reference",
            "api_search",
            "build",
            "call_hierarchy",
            "check",
            "describe",
            "document_symbols",
            "find_references",
            "doctor",
            "find_symbol",
            "rename",
            "run",
            "transform",
        ] {
            assert!(names.iter().any(|candidate| candidate == name), "{names:?}");
        }

        for name in ["import_into_game", "doctor_fix", "game"] {
            assert!(
                !names.iter().any(|candidate| candidate == name),
                "{names:?}"
            );
            assert!(
                game_names.iter().any(|candidate| candidate == name),
                "{game_names:?}"
            );
        }

        for name in ["update_check", "game_setup_status", "game_setup"] {
            assert!(
                !game_names.iter().any(|candidate| candidate == name),
                "{game_names:?}"
            );
        }
    });
}

/// The default toolsets fit a client with a small context window; a tool added to them, or a longer description,
/// must stay within this budget of the `tools/list` response.
const DEFAULT_TOOLS_BYTE_BUDGET: usize = 20_500;

#[test]
fn should_list_only_the_default_toolsets_within_their_budget() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            tools: ToolSelection::default(),
            ..create_options()
        })
        .await;
        let tools = client.list_tools().await;
        let mut names: Vec<&str> = tools
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name"))
            .collect();
        let size = json!({ "tools": tools }).to_string().len();

        names.sort_unstable();

        assert_eq!(
            names,
            [
                "api_reference",
                "api_search",
                "apply_fix",
                "build",
                "call_hierarchy",
                "check",
                "describe",
                "doctor",
                "document_symbols",
                "find_references",
                "find_symbol",
                "guide_read",
                "guide_search",
                "pack",
                "quick_fixes",
                "rename",
                "source_position",
                "transform",
                "world",
            ]
        );
        assert!(
            size < DEFAULT_TOOLS_BYTE_BUDGET,
            "tools/list takes {size} bytes, over the default toolsets' budget of {DEFAULT_TOOLS_BYTE_BUDGET}"
        );
    });
}

#[test]
fn should_add_the_tools_of_a_selected_toolset() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            tools: ToolSelection::DEFAULT_SETS
                .into_iter()
                .chain([Toolset::Run])
                .collect(),
            ..create_options()
        })
        .await;
        let names = client.list_tool_names().await;

        for name in ["run", "run_tests", "benchmark", "check", "build", "doctor"] {
            assert!(names.iter().any(|candidate| candidate == name), "{names:?}");
        }

        assert!(
            !names.iter().any(|name| name.starts_with("session_")),
            "{names:?}"
        );
    });
}

#[test]
fn should_list_the_game_tools_with_game_access_whatever_the_toolsets() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            tools: [Toolset::Run].into_iter().collect(),
            allow_game: true,
            ..create_options()
        })
        .await;
        let mut names = client.list_tool_names().await;

        names.sort_unstable();

        assert_eq!(
            names,
            [
                "benchmark",
                "doctor_fix",
                "game",
                "import_into_game",
                "run",
                "run_tests"
            ]
        );
    });
}

#[test]
fn should_name_the_omitted_toolsets_in_the_instructions() {
    run(async {
        let client = Client::connect(ServerOptions {
            tools: ToolSelection::default(),
            ..create_options()
        })
        .await;
        let complete_client = Client::connect(create_options()).await;

        for text in [
            "(source_position)",
            "(world)",
            "(doctor)",
            "This server omits the toolsets run (",
            "and session (",
            "`greybel mcp --tools code,build,world,setup,run`",
            "`greybel mcp --tools all`",
            "`greybel mcp call <tool>",
            "greyscript-qa (testing and debugging)",
            "greyscript-qa, greyhack-assistant and greyhack-qa need the run and session toolsets.",
        ] {
            assert!(
                client.instructions.contains(text),
                "{}",
                client.instructions
            );
        }

        for text in [
            "session_start with kind",
            "run_tests for several cases",
            "get_shell",
        ] {
            assert!(
                !client.instructions.contains(text),
                "{}",
                client.instructions
            );
            assert!(
                complete_client.instructions.contains(text),
                "{}",
                complete_client.instructions
            );
        }

        for text in ["omits", "--tools", "need the run and session toolsets"] {
            assert!(
                !complete_client.instructions.contains(text),
                "{}",
                complete_client.instructions
            );
        }
    });
}

#[test]
fn should_describe_every_field_of_every_tool() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let mut undescribed_fields = Vec::new();

        for tool in client.list_tools().await {
            let name = tool["name"].as_str().expect("a name");
            let schema = &tool["inputSchema"];
            let nested_objects = schema["$defs"].as_object().into_iter().flatten();

            for (owner, object) in std::iter::once((name.to_owned(), schema)).chain(
                nested_objects.map(|(type_name, object)| (format!("{name}/{type_name}"), object)),
            ) {
                for (field, property) in object["properties"].as_object().into_iter().flatten() {
                    if property["description"].as_str().is_none_or(str::is_empty) {
                        undescribed_fields.push(format!("{owner}.{field}"));
                    }
                }
            }
        }

        assert!(undescribed_fields.is_empty(), "{undescribed_fields:?}");
    });
}

const TOOL_DESCRIPTION_BUDGET: usize = 250;
const FIELD_DESCRIPTION_BUDGET: usize = 150;
/// The appended description of each value of an enum field, such as "`saved`: Omits inline images.".
const ENUM_VALUE_DESCRIPTION_BUDGET: usize = 60;

/// Collects the schema's descriptions longer than their budget: a field's, a definition's or an alternative's text
/// may take [`FIELD_DESCRIPTION_BUDGET`] characters, plus [`ENUM_VALUE_DESCRIPTION_BUDGET`] per value of the enum
/// the field takes directly, as its array's items or as an `anyOf` alternative.
fn collect_long_descriptions(schema: &serde_json::Value, path: &str, violations: &mut Vec<String>) {
    let enum_value_count =
        |schema: &serde_json::Value| schema["enum"].as_array().map_or(0, Vec::len);

    match schema {
        serde_json::Value::Object(fields) => {
            if let Some(description) = fields.get("description").and_then(|value| value.as_str()) {
                let value_count = enum_value_count(schema)
                    + enum_value_count(&schema["items"])
                    + schema["anyOf"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(enum_value_count)
                        .sum::<usize>();
                let budget = FIELD_DESCRIPTION_BUDGET + ENUM_VALUE_DESCRIPTION_BUDGET * value_count;
                let length = description.chars().count();

                if length > budget {
                    violations.push(format!("{path}: {length} characters, over {budget}"));
                }
            }

            for (key, value) in fields {
                collect_long_descriptions(value, &format!("{path}/{key}"), violations);
            }
        }
        serde_json::Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                collect_long_descriptions(value, &format!("{path}/{index}"), violations);
            }
        }
        _ => {}
    }
}

/// Tool definitions take space in a client's context window: details that don't fit these budgets belong in the
/// skill references.
#[test]
fn should_describe_every_tool_and_field_within_the_budget() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            tools: ToolSelection::all(),
            allow_game: true,
            ..create_options()
        })
        .await;
        let mut long_descriptions = Vec::new();

        for tool in client.list_tools().await {
            let name = tool["name"].as_str().expect("a name");
            let length = tool["description"]
                .as_str()
                .map_or(0, |text| text.chars().count());

            if length > TOOL_DESCRIPTION_BUDGET {
                long_descriptions.push(format!(
                    "{name}: {length} characters, over {TOOL_DESCRIPTION_BUDGET}"
                ));
            }

            collect_long_descriptions(
                &tool["inputSchema"],
                &format!("{name}/inputSchema"),
                &mut long_descriptions,
            );
        }

        assert!(
            long_descriptions.is_empty(),
            "descriptions over their budget:\n{}",
            long_descriptions.join("\n")
        );
    });
}

#[test]
fn should_explain_that_session_ids_are_numbers() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .exchange(
                "tools/call",
                json!({ "name": "session_wait", "arguments": { "session": "1" } }),
            )
            .await;

        let message = result["error"]["message"]
            .as_str()
            .or_else(|| result["result"]["content"][0]["text"].as_str())
            .unwrap_or_default();

        assert!(message.contains("session ids are numbers"), "{result}");
    });
}

#[test]
fn should_reject_arguments_the_tool_does_not_declare() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let top_level = client
            .exchange(
                "tools/call",
                json!({ "name": "api_search", "arguments": { "query": "print", "limt": 3 } }),
            )
            .await;
        let child_result = client
            .exchange(
                "tools/call",
                json!({ "name": "run", "arguments": { "code": "print 1", "keys": [{ "key": "w", "at_ms": 300 }] } }),
            )
            .await;
        let map = client
            .exchange(
                "tools/call",
                json!({ "name": "run", "arguments": { "code": "print 1", "variables": { "ANY": "1" } } }),
            )
            .await;

        assert_eq!(
            (
                top_level["error"]["message"].as_str(),
                child_result["error"]["message"].as_str(),
                map["error"].is_null()
            ),
            (
                Some("`limt` isn't a parameter; the tool takes `query`."),
                Some(
                    "`keys[0].at_ms` isn't a parameter; `keys[0]` takes `at_poll`, `at_seconds`, `duration_seconds`, `key`, `polls`, `repeat_seconds`, `until_seconds`."
                ),
                true
            )
        );
    });
}

const CASE_FIELDS: &str = "`compare_image`, `compare_path`, `compare_window_image`, `compare_window_path`, \
                           `contains`, `excludes`, `expected_events`, `expected_exit`, `expected_output`, \
                           `expected_window`, `features`, \
                           `input`, `keys_from`, `keys`, `name`, `numbers`, `params`, `path`, `screenshot_path`, \
                           `terminal`, `timeout_seconds`, `window_events_from`, `window_events`, `window_height`, \
                           `window_screenshot_path`, `window_width`";

#[test]
fn should_reject_unknown_fields_of_a_test_case() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut messages = Vec::new();

        for arguments in [
            json!({ "code": "print(\"hello\")", "cases": [{ "name": "bogus", "bogus_key": 1, "contains": ["hello"] }] }),
            json!({ "cases": [{ "code": "print(\"hello\")", "contains": ["hello"] }] }),
            json!({ "code": "print(1)", "cases": [{ "numbers": [{ "after": "a", "least": 1 }] }] }),
        ] {
            let result = client
                .exchange(
                    "tools/call",
                    json!({ "name": "run_tests", "arguments": arguments }),
                )
                .await;

            messages.push(result["error"]["message"].as_str().map(str::to_owned));
        }

        assert_eq!(
            messages,
            [
                Some(format!(
                    "`cases[0].bogus_key` isn't a parameter; `cases[0]` (\"bogus\") takes {CASE_FIELDS}."
                )),
                Some(format!(
                    "`cases[0].code` isn't a parameter; `cases[0]` takes {CASE_FIELDS}. `code` is a parameter of \
                     the tool, not of `cases[0]`: give it at the top level."
                )),
                Some(
                    "`cases[0].numbers[0].least` isn't a parameter; `cases[0].numbers[0]` takes `after`, `max`, `min`."
                        .to_owned()
                ),
            ]
        );
    });
}

#[test]
fn should_reject_unknown_fields_of_a_cases_file() {
    let path = std::env::temp_dir().join(format!(
        "greybel-mcp-unknown-case-field-{}.json",
        std::process::id()
    ));

    std::fs::write(
        &path,
        r#"{"cases": [{"name": "left", "code": "print(1)", "contains": ["1"]}]}"#,
    )
    .expect("writes the cases");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({ "code": "print(1)", "cases_path": path.display().to_string() }),
            )
            .await;

        assert!(is_error, "{text}");
        assert_eq!(
            text,
            format!(
                "The cases of {} can't be read: `cases[0].code` isn't a parameter; `cases[0]` (\"left\") takes \
                 {CASE_FIELDS}. `code` is a parameter of the tool, not of `cases[0]`: give it at the top level.",
                path.display()
            )
        );
    });
}

#[test]
fn should_name_top_level_fields_given_in_programs_and_key_presses() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let program = client
            .exchange(
                "tools/call",
                json!({ "name": "run", "arguments": { "programs": [
                    { "name": "server", "code": "print 1", "in_game": true },
                    { "code": "print 2" },
                ] } }),
            )
            .await;
        let session_key = client
            .exchange(
                "tools/call",
                json!({ "name": "session_start", "arguments": { "kind": "run", "code": "print 1", "keys": [{ "key": "w", "seed": "a" }] } }),
            )
            .await;
        let program_message = program["error"]["message"].as_str().unwrap_or_default();

        assert!(
            program_message.starts_with(
                "`programs[0].in_game` isn't a parameter; `programs[0]` (\"server\") takes `code`, "
            ) && program_message.ends_with(
                "`in_game` is a parameter of the tool, not of `programs[0]`: give it at the top level."
            ),
            "{program}"
        );
        assert_eq!(
            session_key["error"]["message"].as_str(),
            Some(
                "`keys[0].seed` isn't a parameter; `keys[0]` takes `at_poll`, `at_seconds`, `duration_seconds`, \
                 `key`, `polls`, `repeat_seconds`, `until_seconds`. `seed` is a parameter of the tool, not of \
                 `keys[0]`: give it at the top level."
            ),
            "{session_key}"
        );
    });
}

/// A client that decodes arguments with the schema, such as OpenCode, drops the undeclared fields of an object with
/// `additionalProperties: false` before sending them, so the server couldn't reject them.
#[test]
fn should_publish_input_schemas_that_keep_undeclared_fields() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let strict_schema_tools: Vec<String> = client
            .list_tools()
            .await
            .iter()
            .filter(|tool| {
                tool["inputSchema"]
                    .to_string()
                    .contains(r#""additionalProperties":false"#)
            })
            .map(|tool| tool["name"].as_str().unwrap_or_default().to_owned())
            .collect();

        assert_eq!(strict_schema_tools, Vec::<String>::new());
    });
}

#[test]
fn should_list_enum_values_where_a_field_uses_them() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let tools = client.list_tools().await;
        let run = tools
            .iter()
            .find(|tool| tool["name"] == "run")
            .expect("the run tool");
        let images = &run["inputSchema"]["properties"]["images"];
        let text = images.to_string();

        assert!(!text.contains("$ref"), "{images}");
        assert!(text.contains(r#""inline","saved""#), "{images}");
        assert!(text.contains("`saved`: Omits inline images;"), "{images}");
        assert!(
            run["inputSchema"]["$defs"].get("ImageDetail").is_none(),
            "{}",
            run["inputSchema"]
        );
    });
}

/// A field's own description names what it is; each value is described once, by the value's description appended
/// to it, also for a field that takes the enum as an alternative to `true` or `null`.
#[test]
fn should_describe_each_enum_value_once() {
    run(async {
        let mut client = Client::connect(ServerOptions {
            tools: ToolSelection::all(),
            ..create_options()
        })
        .await;
        let tools = client.list_tools().await;
        let run = tools
            .iter()
            .find(|tool| tool["name"] == "run")
            .expect("the run tool");
        let terminal = run["inputSchema"]["properties"]["terminal"]["description"]
            .as_str()
            .unwrap_or_default();
        let report = run["inputSchema"]["properties"]["report"]["description"]
            .as_str()
            .unwrap_or_default();

        let (field_text, value_texts) = terminal.split_once(" `auto`: ").expect("the values");

        assert_eq!(
            field_text,
            "Terminal text in the result; default `auto`. Reports, screenshots, frames and performance are \
             unaffected."
        );

        for value in ["full", "text", "none"] {
            assert_eq!(
                value_texts.matches(&format!("`{value}`: ")).count(),
                1,
                "{terminal}"
            );
        }

        for value in ["summary", "styles", "geometry", "lines"] {
            assert_eq!(
                report.matches(&format!("`{value}`: ")).count(),
                1,
                "{report}"
            );
        }
    });
}
