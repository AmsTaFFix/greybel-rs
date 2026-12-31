use greybel_lsp::LibraryModuleRead;
use greybel_lsp::types::{self as lsp, Notification as _};
use serde_json::json;

use crate::support::{Client, create_uri};

const PROGRAM: &str = "#import greybel from \"greybel:util\"\nprint(greybel.init)";

#[test]
fn should_point_definitions_into_a_library_module_and_read_its_source() {
    let mut client = Client::start(&[("main.src", PROGRAM)]);

    client.open("main.src", PROGRAM);

    let definition =
        client.request::<lsp::DefinitionRequest>(Client::create_position_params("main.src", 1, 15));
    let Some(lsp::DefinitionResponse::Definition(lsp::Definition::LocationList(locations))) =
        definition.clone()
    else {
        panic!("a definition: {definition:?}");
    };
    let source = client.request::<LibraryModuleRead>(json!({ "uri": locations[0].uri.0 }));
    let absent = client.request::<LibraryModuleRead>(json!({ "uri": create_uri("main.src") }));

    assert_eq!(locations[0].uri.0, "greybel:util");
    assert!(
        source.is_some_and(|text| text.contains("export init = ")),
        "the module's source"
    );
    assert_eq!(absent, None);
}

#[test]
fn should_hover_inside_an_open_library_module() {
    let mut client = Client::start(&[("main.src", PROGRAM)]);
    let source = client
        .request::<LibraryModuleRead>(json!({ "uri": "greybel:util" }))
        .expect("the module's source");
    let line = source
        .lines()
        .position(|line| line.starts_with("export init"))
        .expect("the function");

    client.notify_value(
        lsp::DidOpenTextDocumentNotification::METHOD.as_str(),
        json!({ "textDocument": { "uri": "greybel:util", "languageId": "greyscript", "version": 1, "text": source } }),
    );

    let hover = client.request::<lsp::HoverRequest>(json!({
        "textDocument": { "uri": "greybel:util" },
        "position": { "line": line, "character": 8 }
    }));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(content.value.contains("init"), "{}", content.value);
}

#[test]
fn should_still_type_a_library_module_after_its_editor_closes() {
    let mut client = Client::start(&[("main.src", PROGRAM)]);
    let source = client
        .request::<LibraryModuleRead>(json!({ "uri": "greybel:util" }))
        .expect("the module's source");

    client.open("main.src", PROGRAM);
    client.notify_value(
        lsp::DidOpenTextDocumentNotification::METHOD.as_str(),
        json!({ "textDocument": { "uri": "greybel:util", "languageId": "greyscript", "version": 1, "text": source } }),
    );
    client.notify_value(
        lsp::DidCloseTextDocumentNotification::METHOD.as_str(),
        json!({ "textDocument": { "uri": "greybel:util" } }),
    );

    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 1, 15));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        content.value.contains("init: function(): number"),
        "{}",
        content.value
    );
}

#[test]
fn should_read_library_modules_with_every_syntax_feature_in_a_project_without_types() {
    let mut client = Client::start(&[
        (
            "greybel.json",
            "{\"syntax\":{\"types\":false,\"classes\":false}}",
        ),
        ("main.src", PROGRAM),
    ]);

    client.open("main.src", PROGRAM);

    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 1, 15));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
    assert!(client.collect_codes("greybel:util").is_empty());
    assert!(
        content.value.contains("init: function(): number"),
        "{}",
        content.value
    );
}

#[test]
fn should_read_library_modules_with_every_syntax_feature_when_the_editor_turns_types_off() {
    let mut client = Client::with_settings(
        &[("main.src", PROGRAM)],
        json!({ "source": { "syntax": { "types": false, "classes": false } } }),
    );

    client.open("main.src", PROGRAM);

    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 1, 15));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        content.value.contains("init: function(): number"),
        "{}",
        content.value
    );
}

#[test]
fn should_read_library_modules_in_the_greyscript_dialect() {
    let mut client = Client::with_dialect(&[("main.src", PROGRAM)], "greyscript");

    client.open("main.src", PROGRAM);

    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 1, 15));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        content.value.contains("init: function(): number"),
        "{}",
        content.value
    );
}

#[test]
fn should_type_the_admin_object_of_greybel_admin() {
    let program = "#import admin from \"greybel:admin\"\nprint(admin.networks)";
    let mut client = Client::with_dialect(&[("main.src", program)], "greyscript");

    client.open("main.src", program);

    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 1, 14));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
    assert!(
        content.value.contains("admin.networks"),
        "{}",
        content.value
    );
}

#[test]
fn should_complete_and_hover_the_methods_of_a_scene() {
    let program =
        "#import scene from \"greybel:scene\"\nview = scene.Scene.create(0, 0, 8, 8)\nview.show";
    let mut client = Client::start(&[("main.src", program)]);

    client.open("main.src", program);

    let add = client.completion("main.src", 2, 5, "add_sprite");
    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 2, 7));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
    assert_eq!(add.label, "add_sprite");
    assert!(content.value.contains("show"), "{}", content.value);
    assert!(
        content
            .value
            .contains("Show the current state of the scene's objects; call once per frame"),
        "{}",
        content.value
    );
}

#[test]
fn should_hover_the_members_of_a_decoded_response() {
    let program = "#import codec from \"greybel:termbase/terminal-extension\"\nresponse = codec.decode_response(\"\")[0]\nif response != null and response.kind == \"snapshot\" then print(response.terminal)";
    let mut client = Client::start(&[("main.src", program)]);

    client.open("main.src", program);

    let hover = |client: &mut Client, character| {
        let hover = client
            .request::<lsp::HoverRequest>(Client::create_position_params("main.src", 2, character));
        let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
            panic!("markup");
        };

        content.value
    };
    let response = hover(&mut client, 3);
    let terminal = hover(&mut client, 75);

    assert!(response.contains("SnapshotResponse"), "{response}");
    assert!(
        terminal.contains("terminal: TerminalSection or null"),
        "{terminal}"
    );
}

#[test]
fn should_point_a_class_of_a_library_module_to_its_declaration() {
    let program = "#import scene from \"greybel:scene\"\nc = scene.Scene\n";
    let mut client = Client::start(&[("main.src", program)]);

    client.open("main.src", program);

    let definition =
        client.request::<lsp::DefinitionRequest>(Client::create_position_params("main.src", 1, 12));
    let Some(lsp::DefinitionResponse::Definition(lsp::Definition::LocationList(locations))) =
        definition.clone()
    else {
        panic!("a definition: {definition:?}");
    };

    assert_eq!(locations.len(), 1, "{locations:?}");
    assert_eq!(locations[0].uri.0, "greybel:scene", "{locations:?}");
}

#[test]
fn should_not_report_diagnostics_in_an_open_library_module() {
    let program = "#import greybel from \"greybel:util\"\nvalue = greybel.init";
    let mut client = Client::with_settings(
        &[("main.src", program)],
        json!({ "source": { "diagnostics": { "missing-let": "warning" } } }),
    );
    let source = client
        .request::<LibraryModuleRead>(json!({ "uri": "greybel:util" }))
        .expect("the module's source");

    client.open("main.src", program);
    client.notify_value(
        lsp::DidOpenTextDocumentNotification::METHOD.as_str(),
        json!({ "textDocument": { "uri": "greybel:util", "languageId": "greyscript", "version": 1, "text": source } }),
    );

    assert_eq!(client.collect_codes("main.src"), ["missing-let"]);
    assert!(
        client
            .diagnostics
            .get("greybel:util")
            .is_none_or(Vec::is_empty),
        "{:?}",
        client.diagnostics.get("greybel:util")
    );
}
