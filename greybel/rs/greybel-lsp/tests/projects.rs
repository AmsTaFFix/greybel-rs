use greybel_lsp::types::Request as _;
use greybel_lsp::{ImportSearch, types as lsp};
use serde_json::{Value, json};

use crate::support::{Client, create_label, create_uri};

fn notify_manifest_change(client: &mut Client, path: &str, kind: i32) {
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": create_uri(path), "type": kind }] }),
    );
}

fn definition_uri(client: &mut Client, path: &str, line: u32, character: u32) -> String {
    let definition = client
        .request::<lsp::DefinitionRequest>(Client::create_position_params(path, line, character));
    let Some(lsp::DefinitionResponse::Definition(lsp::Definition::LocationList(locations))) =
        definition
    else {
        panic!("a definition: {definition:?}, {:?}", client.diagnostics);
    };

    locations[0].uri.0.clone()
}

fn project_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("greybel.json", "{}"),
        ("lib/x.src", "root_value = 1\n"),
        ("main.src", "#include \"/lib/x.src\"\nprint root_value\n"),
        ("tools/greybel.json", "{}"),
        ("tools/lib/x.src", "tool_value = 1\n"),
        (
            "tools/main.src",
            "#include \"/lib/x.src\"\nprint tool_value\n",
        ),
    ]
}

#[test]
fn should_resolve_absolute_imports_from_each_project_folder() {
    let mut client = Client::start(&project_files());

    client.open("main.src", "#include \"/lib/x.src\"\nprint root_value\n");
    client.open(
        "tools/main.src",
        "#include \"/lib/x.src\"\nprint tool_value\n",
    );

    assert!(client.collect_codes("main.src").is_empty());
    assert!(
        client.collect_codes("tools/main.src").is_empty(),
        "{:?}",
        client.collect_codes("tools/main.src")
    );
    assert_eq!(
        definition_uri(&mut client, "main.src", 1, 6),
        create_uri("lib/x.src")
    );
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.src")
    );
}

#[test]
fn should_resolve_extensionless_imports_with_project_extensions() {
    let mut client = Client::start(&[
        ("greybel.json", "{\"extensions\":[\"src\"]}"),
        ("lib/x.src", "root_value = 1\n"),
        ("tools/greybel.json", "{\"extensions\":[\"tool\"]}"),
        ("tools/lib/x.tool", "tool_value = 1\n"),
    ]);

    client.open("tools/main.src", "#include \"/lib/x\"\nprint tool_value\n");

    assert!(client.collect_codes("tools/main.src").is_empty());
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.tool")
    );
}

#[test]
fn should_parse_with_each_projects_strict_mode() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        ("tools/greybel.json", "{\"strictMode\":true}"),
    ]);
    let source = "x = 0xFF\nprint x\n";

    client.open("main.src", source);
    client.open("tools/main.src", source);

    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
    assert!(!client.collect_codes("tools/main.src").is_empty());
}

#[test]
fn should_apply_each_projects_diagnostic_levels() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        (
            "tools/greybel.json",
            "{\"diagnostics\":{\"unresolved-reference\":\"off\"}}",
        ),
    ]);

    client.open("main.src", "print missing\n");
    client.open("tools/main.src", "print missing\n");

    assert_eq!(client.collect_codes("main.src"), ["unresolved-reference"]);
    assert!(client.collect_codes("tools/main.src").is_empty());
}

#[test]
fn should_update_projects_on_manifest_create_change_and_delete() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        ("lib/x.src", "root_value = 1\n"),
        ("tools/lib/x.src", "tool_value = 1\n"),
    ]);
    let root_source = "#include \"/lib/x.src\"\nprint root_value\n";
    let tool_source = "#include \"/lib/x.src\"\nprint tool_value\n";

    client.open("tools/main.src", root_source);
    assert!(client.collect_codes("tools/main.src").is_empty());

    client.files.insert(
        create_uri("tools/greybel.json"),
        "{\"diagnostics\":{\"unresolved-reference\":\"off\"}}".to_owned(),
    );
    notify_manifest_change(&mut client, "tools/greybel.json", 1);
    client.change("tools/main.src", 2, &json!([{ "text": tool_source }]));

    let imports = client.request::<ImportSearch>(json!({ "uri": create_uri("tools/main.src") }));

    assert_eq!(imports, [create_uri("tools/lib/x.src")]);
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.src")
    );
    assert!(client.collect_codes("tools/main.src").is_empty());

    client
        .files
        .insert(create_uri("tools/greybel.json"), "{}".to_owned());
    notify_manifest_change(&mut client, "tools/greybel.json", 2);
    assert!(client.collect_codes("tools/main.src").is_empty());
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("tools/lib/x.src")
    );

    client.files.remove(&create_uri("tools/greybel.json"));
    notify_manifest_change(&mut client, "tools/greybel.json", 3);
    client.change("tools/main.src", 3, &json!([{ "text": root_source }]));
    assert_eq!(
        definition_uri(&mut client, "tools/main.src", 1, 6),
        create_uri("lib/x.src")
    );
}

#[test]
fn should_use_client_settings_outside_every_project() {
    let mut client = Client::with_settings(
        &[
            ("tools/greybel.json", "{}"),
            ("main.src", "#include \"/lib/x\"\nprint tool_value\n"),
            ("lib/x.custom", "tool_value = 1\n"),
        ],
        json!({ "source": { "extensions": ["custom"] } }),
    );

    client.open("main.src", "#include \"/lib/x\"\nprint tool_value\n");

    assert!(client.collect_codes("main.src").is_empty());
    assert_eq!(
        definition_uri(&mut client, "main.src", 1, 6),
        create_uri("lib/x.custom")
    );
}

#[test]
fn should_report_an_invalid_manifest_and_use_its_last_valid_settings() {
    let mut client = Client::start(&[
        ("greybel.json", "{}"),
        (
            "tools/greybel.json",
            "{\"diagnostics\":{\"unresolved-reference\":\"off\"}}",
        ),
    ]);

    client.open("tools/main.src", "print missing\n");
    assert!(client.collect_codes("tools/main.src").is_empty());

    client.files.insert(
        create_uri("tools/greybel.json"),
        "{\"strictMode\":".to_owned(),
    );
    notify_manifest_change(&mut client, "tools/greybel.json", 2);

    assert!(client.collect_codes("tools/main.src").is_empty());
    assert_eq!(client.messages.len(), 1);
    assert!(client.messages[0].contains("greybel-lsp ignores"));
}

#[test]
fn should_use_project_format_settings() {
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"format\":{\"indentation\":\"Whitespace\",\"indentationSpaces\":2}}",
        ),
        (
            "tools/greybel.json",
            "{\"format\":{\"indentation\":\"Tab\"}}",
        ),
    ]);

    client.open("main.src", "if true then\nprint 1\nend if\n");
    client.open("tools/main.src", "if true then\nprint 1\nend if\n");

    let format = |client: &mut Client, path: &str| -> Vec<Value> {
        let edits = client
            .request::<lsp::DocumentFormattingRequest>(json!({
                "textDocument": { "uri": create_uri(path) },
                "options": { "tabSize": 4, "insertSpaces": true }
            }))
            .expect("format edits");

        edits.into_iter().map(|edit| edit.new_text.into()).collect()
    };
    let root = format(&mut client, "main.src");
    let tools = format(&mut client, "tools/main.src");

    assert!(root[0].as_str().expect("text").contains("\n  print 1"));
    assert!(tools[0].as_str().expect("text").contains("\n\tprint 1"));
}

#[test]
fn should_analyse_with_the_project_build_variables() {
    let source = "#if DEBUG\ndebug_value = 1\n#else\nrelease_value = 1\n#endif\nprint #envar ASSET_FOLDER\nprint #envar MISSING\n";
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"build\":{\"assets\":{\"files\":[\"data/*.txt\"]}}}",
        ),
        (".env", "DEBUG=1\n"),
        ("main.src", source),
    ]);

    client.open("main.src", source);

    let hover = client
        .request::<lsp::HoverRequest>(Client::create_position_params("main.src", 5, 15))
        .expect("a hover");

    assert!(
        format!("{hover:?}").contains("#envar ASSET_FOLDER = \\\"/root/assets/\\\""),
        "{hover:?}"
    );
    assert_eq!(
        client.collect_codes("main.src"),
        ["inactive-code", "unknown-envar"]
    );

    client
        .files
        .insert(create_uri(".env"), "DEBUG=0\n".to_owned());
    notify_manifest_change(&mut client, ".env", 2);
    client.change("main.src", 2, &json!([{ "text": source }]));

    let diagnostics = client
        .diagnostics
        .get(&create_uri("main.src"))
        .cloned()
        .unwrap_or_default();
    let inactive_lines: Vec<u32> = diagnostics
        .iter()
        .filter(|diagnostic| format!("{:?}", diagnostic.message).contains("Inactive"))
        .map(|diagnostic| diagnostic.range.start.line)
        .collect();

    assert_eq!(inactive_lines, [0]);
}

#[test]
fn should_type_check_a_generated_pack_module_without_diagnostics() {
    let module = "// Generated by greybel pack from build.pack \"art.pak\"; edit greybel.json instead.\n#import scene from \"greybel:scene\"\n\nexport const FILES = [\n\t#envar ASSET_FOLDER + \"art.pak\",\n\t#envar ASSET_FOLDER + \"art.2.pak\",\n]\nexport const PALETTE = [\"ff0000\"]\nexport const PACK = scene.ImagePack.create(FILES, [\n\t[64, 64],\n\t[64, 128, 32, 120],\n])\nexport const IMAGES = {\n\t\"art/a.png\": PACK.images[0],\n\t\"art/b.png\": PACK.images[1],\n}\n";
    let source = "#import scene from \"greybel:scene\"\n#import art from \"art.src\"\nfiles = art.FILES\nview = scene.Scene.create(0, 0, 64, 64)\nview.add_sprite(art.IMAGES[\"art/a.png\"], 0, 0)\nprint files[0] + art.IMAGES[\"art/b.png\"].height\n";
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"build\":{\"pack\":[{\"files\":[\"art/*.png\"],\"palette\":\"palette.txt\",\"output\":\"art.pak\",\"module\":\"art.src\"}]}}",
        ),
        ("art.src", module),
        ("main.src", source),
    ]);

    client.open("art.src", module);
    client.open("main.src", source);

    assert_eq!(client.collect_codes("art.src"), Vec::<String>::new());
    assert_eq!(client.collect_codes("main.src"), Vec::<String>::new());
}

#[test]
fn should_report_export_in_an_entry_file() {
    let entry = "export result = function()\n\treturn 42\nend function\nprint(result)\n";
    let mut client = Client::start(&[("entry.src", entry)]);

    client.open("entry.src", entry);

    assert_eq!(client.collect_codes("entry.src"), ["export-outside-module"]);
}

#[test]
fn should_report_export_in_a_greybel_json_entry_that_another_entry_imports() {
    let tool = "export result = 42\nprint result\n";
    let mut client = Client::start(&[
        ("greybel.json", r#"{ "entries": ["main.src", "tool.src"] }"#),
        (
            "main.src",
            "#import tool from \"tool.src\"\nprint tool.result\n",
        ),
        ("tool.src", tool),
    ]);

    client.open("tool.src", tool);

    assert_eq!(client.collect_codes("tool.src"), ["export-outside-module"]);
}

const NESTED_MANIFEST: &str = "{ \"entries\": [\"src/main.src\"], \"extensions\": [\"src\"] }";

fn nested_project_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("greybel.json", NESTED_MANIFEST),
        ("src/lib/table.src", "TABLE = {\"name\": \"outer\"}\n"),
        (
            "src/main.src",
            "import_code(\"/src/lib/table.src\")\nprint(\"outer: \" + TABLE.name)\n",
        ),
        ("tools/other/greybel.json", NESTED_MANIFEST),
        (
            "tools/other/src/lib/table.src",
            "TABLE = {\"name\": \"other\"}\n",
        ),
        (
            "tools/other/src/main.src",
            "import_code(\"/src/lib/table.src\")\nprint(\"other: \" + TABLE.name)\n",
        ),
    ]
}

#[test]
fn should_keep_references_and_rename_inside_the_project_of_a_global() {
    let files = nested_project_files();
    let mut client = Client::start(&files);

    client.open("src/lib/table.src", files[1].1);

    let position = json!({
        "textDocument": { "uri": create_uri("src/lib/table.src") },
        "position": { "line": 0, "character": 0 },
    });
    let mut references: Vec<String> = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": position["textDocument"],
            "position": position["position"],
            "context": { "includeDeclaration": true }
        }))
        .expect("references")
        .into_iter()
        .map(|location| location.uri.0)
        .collect();
    let edit = client
        .request::<lsp::RenameRequest>(json!({
            "textDocument": position["textDocument"],
            "position": position["position"],
            "newName": "ROWS"
        }))
        .expect("an edit");
    let mut files: Vec<String> = edit
        .changes
        .expect("changes")
        .into_keys()
        .map(|uri| uri.0)
        .collect();
    let outer_files = [create_uri("src/lib/table.src"), create_uri("src/main.src")];

    references.sort();
    files.sort();
    assert_eq!(references, outer_files);
    assert_eq!(files, outer_files);
}

#[test]
fn should_refuse_to_rename_in_the_files_of_a_nested_project() {
    let main = "import_code(\"/tools/other/src/lib/table.src\")\nprint(TABLE.name)\n";
    let mut files = nested_project_files();

    files[2].1 = main;

    let mut client = Client::start(&files);

    client.open("src/main.src", main);

    let error = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("src/main.src") },
                "position": { "line": 1, "character": 6 },
                "newName": "ROWS"
            }),
        )
        .expect_err("a refusal");

    assert_eq!(
        error.message,
        format!(
            "Can't rename: {}:1 uses it, and it belongs to another project.",
            create_label("tools/other/src/lib/table.src")
        )
    );
}

#[test]
fn should_refuse_to_rename_a_method_that_one_call_links_to_another_project() {
    let main = "import_code(\"/tools/other/src/lib/robot.src\")\nCat = {}\nCat.describe = function\n  return \"mew\"\nend function\ntalk = function(thing)\n  return thing.describe\nend function\nprint(talk(Cat))\nprint(talk(Robot))\n";
    let files = vec![
        ("greybel.json", NESTED_MANIFEST),
        ("src/main.src", main),
        ("tools/other/greybel.json", NESTED_MANIFEST),
        (
            "tools/other/src/lib/robot.src",
            "Robot = {}\nRobot.describe = function\n  return \"beep\"\nend function\n",
        ),
    ];
    let mut client = Client::start(&files);

    client.open("src/main.src", main);

    let error = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("src/main.src") },
                "position": { "line": 2, "character": 4 },
                "newName": "meow"
            }),
        )
        .expect_err("a refusal");

    assert_eq!(
        error.message,
        format!(
            "Can't rename: {}:2 uses it, and it belongs to another project.",
            create_label("tools/other/src/lib/robot.src")
        )
    );
}

#[test]
fn should_check_a_module_that_no_entry_imports_as_a_module_and_an_entry_as_the_program() {
    let main = "export label = \"main\"\nprint label\n";
    let potion = "#import util from \"util.src\"\nexport coat = function(owner)\n  return util.wrap(owner)\nend function\n";
    let util = "export wrap = function(value)\n  return \"[\" + value + \"]\"\nend function\n";
    let mut client = Client::start(&[
        ("greybel.json", NESTED_MANIFEST),
        ("src/main.src", main),
        ("src/potion.src", potion),
        ("src/util.src", util),
    ]);

    client.open("src/main.src", main);
    client.open("src/potion.src", potion);

    let messages = |client: &Client, path: &str| -> Vec<lsp::Message> {
        client
            .diagnostics
            .get(&create_uri(path))
            .into_iter()
            .flatten()
            .map(|diagnostic| diagnostic.message.clone())
            .collect()
    };

    assert_eq!(messages(&client, "src/potion.src"), []);
    assert_eq!(
        messages(&client, "src/main.src"),
        [lsp::Message::String(
            "\"export\" only works in a module loaded with #import; here it runs in the main program, which has no \"module\".".to_owned()
        )]
    );
}

fn list_workspace_symbols(client: &mut Client, query: &str) -> Vec<String> {
    let symbols = client
        .request_value(
            lsp::WorkspaceSymbolRequest::METHOD.as_str(),
            json!({ "query": query }),
        )
        .expect("symbols");

    symbols
        .as_array()
        .expect("symbols")
        .iter()
        .filter_map(|symbol| symbol["name"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn should_exclude_build_output_from_the_workspace() {
    let mut client = Client::start(&[
        ("greybel.json", "{ \"build\": { \"output\": \"out\" } }"),
        ("main.src", "main_value = 1\n"),
        ("out/main.src", "built_value = 1\n"),
        ("build/main.src", "kept_value = 1\n"),
    ]);

    assert_eq!(
        list_workspace_symbols(&mut client, "value"),
        ["kept_value", "main_value"]
    );
}

#[test]
fn should_search_no_created_path_in_the_build_output() {
    let mut client = Client::start(&[
        ("greybel.json", "{ \"build\": { \"output\": \"out\" } }"),
        ("main.src", "main_value = 1\n"),
    ]);

    client.requests.clear();
    client.notify_value(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [
            { "uri": create_uri("out/lib"), "type": 1 },
            { "uri": create_uri("out/main.o"), "type": 1 }
        ] }),
    );

    assert!(client.requests.is_empty(), "{:?}", client.requests);
}

#[test]
fn should_search_files_with_the_manifest_exclusion() {
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{ \"exclude\": \"**/{node_modules,.*,vendor}/**\" }",
        ),
        ("main.src", "main_value = 1\n"),
        ("vendor/lib.src", "vendor_value = 1\n"),
    ]);

    assert_eq!(
        client.file_search_exclusions.last(),
        Some(&Some("**/{node_modules,.*,vendor}/**".to_owned()))
    );
    assert_eq!(list_workspace_symbols(&mut client, "value"), ["main_value"]);
}
