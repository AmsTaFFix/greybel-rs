use greybel_lsp::PossibleReferences;
use greybel_lsp::types::{self as lsp, Request as _};
use serde_json::json;

use crate::support::{
    Client, LIBRARY, MAIN, SLOT_FILES, create_label, create_lsp_position, create_project,
    create_project_with_definition_links, create_project_with_greet_completion,
    create_project_with_greet_rename, create_project_with_menu, create_project_with_open_main,
    create_project_with_slots, create_uri, inlay_hints, list_document_edits, rename_delete,
    rename_greet,
};

#[test]
fn should_hover_with_the_documentation_of_an_include() {
    let mut client = create_project();

    client.requests.clear();
    client.open("main.src", MAIN);

    let hover: Option<lsp::Hover> =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 1, 11));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert_eq!(content.kind, lsp::MarkupKind::Markdown);
    assert!(
        content
            .value
            .starts_with("```greyscript-signature\ngreet: function("),
        "{}",
        content.value
    );
    assert!(content.value.contains("Says hello."), "{}", content.value);
}

const DOCUMENTED: &str = "// Opens a door.
// @param {string} key  fits the lock
// @param {number} count
// @returns {boolean}  it is open
// @example open(1, 2)
open = function(key, count)
  return true
end function
open(1, 2)
open";

const DOOR_TEXTS: &str = "Opens a door.\n\n---\n\n- `key`: fits the lock\n- Returns: it is open\n\n---\n\n#### Examples\n";

#[test]
fn should_show_the_texts_of_parameters_and_results() {
    let mut client = Client::start(&[]);

    client.open("main.src", DOCUMENTED);

    let hover: Option<lsp::Hover> =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 8, 1));
    let lsp::Contents::MarkupContent(hover) = hover.expect("a hover").contents else {
        panic!("markup");
    };
    let item = client.completion("main.src", 9, 4, "open");
    let item = client.request::<lsp::CompletionResolveRequest>(serde_json::to_value(item).unwrap());
    let Some(lsp::Documentation::MarkupContent(completion)) = item.documentation else {
        panic!("documentation");
    };

    assert!(hover.value.contains(DOOR_TEXTS), "{}", hover.value);
    assert!(
        completion.value.starts_with(DOOR_TEXTS),
        "{}",
        completion.value
    );
}

#[test]
fn should_show_the_text_of_a_parameter_once_in_signature_help() {
    let mut client = Client::start(&[]);

    client.open("main.src", DOCUMENTED);

    let help = client
        .request::<lsp::SignatureHelpRequest>(Client::create_position_params("main.src", 8, 5));
    let text = serde_json::to_string(&help).unwrap();

    assert_eq!(text.matches("fits the lock").count(), 1, "{text}");
    assert_eq!(text.matches("it is open").count(), 1, "{text}");
}

#[test]
fn should_defer_completion_documentation_to_resolve() {
    let mut client = create_project_with_greet_completion();

    let greet = client.completion("main.src", 1, 1, "greet");

    assert!(greet.documentation.is_none());
    assert!(greet.data.is_some());
}

#[test]
fn should_document_a_completion_on_resolve() {
    let mut client = create_project_with_greet_completion();
    let greet = client.completion("main.src", 1, 1, "greet");

    let resolved_item =
        client.request::<lsp::CompletionResolveRequest>(serde_json::to_value(greet).unwrap());

    let Some(lsp::Documentation::MarkupContent(documentation)) = resolved_item.documentation else {
        panic!("documentation");
    };

    assert!(
        documentation.value.contains("Says hello."),
        "{}",
        documentation.value
    );
}

#[test]
fn should_rename_in_closed_files_including_the_library() {
    let mut client = create_project_with_greet_rename();
    let edit = client
        .request::<lsp::RenameRequest>(rename_greet("welcome"))
        .expect("an edit");
    let mut files: Vec<String> = edit
        .changes
        .expect("changes")
        .into_keys()
        .map(|uri| uri.0)
        .collect();

    files.sort();
    assert_eq!(
        files,
        [
            create_uri("lib/greet.src"),
            create_uri("main.src"),
            create_uri("tool.src")
        ]
    );
}

#[test]
fn should_ask_to_confirm_renaming_uses_on_receivers_of_unknown_type() {
    let mut client = create_project_with_slots(true);
    let edit = client
        .request_value(lsp::RenameRequest::METHOD.as_str(), rename_delete("remove"))
        .expect("an edit");

    assert!(edit.get("changes").is_none(), "{edit}");
    assert_eq!(
        list_document_edits(&edit),
        [
            (create_uri("launcher.src"), 8, None),
            (create_uri("main.src"), 6, Some("possible-use".to_owned())),
            (create_uri("save_slots.src"), 6, None),
        ]
    );
    assert_eq!(
        edit["changeAnnotations"]["possible-use"]["needsConfirmation"],
        json!(true)
    );
}

#[test]
fn should_not_rename_in_library_modules() {
    let mut client = create_project_with_menu();
    let edit = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 2, "character": 6 },
                "newName": "step_choice"
            }),
        )
        .expect("an edit");

    assert_eq!(
        list_document_edits(&edit),
        [
            (create_uri("main.src"), 2, None),
            (create_uri("main.src"), 6, Some("possible-use".to_owned())),
        ]
    );
}

#[test]
fn should_refuse_to_rename_a_function_of_a_library_module() {
    let mut client = create_project_with_menu();
    let error = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 8, "character": 10 },
                "newName": "place"
            }),
        )
        .expect_err("a refusal");

    assert!(
        error.message.starts_with("Can't rename: greybel:terminal:"),
        "{}",
        error.message
    );
}

#[test]
fn should_leave_uses_on_receivers_of_unknown_type_and_say_so_without_change_annotations() {
    let mut client = create_project_with_slots(false);
    let edit = client
        .request::<lsp::RenameRequest>(rename_delete("remove"))
        .expect("an edit");
    let mut files: Vec<String> = edit
        .changes
        .expect("changes")
        .into_keys()
        .map(|uri| uri.0)
        .collect();
    let references = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": { "uri": create_uri("save_slots.src") },
            "position": { "line": 6, "character": 12 },
            "context": { "includeDeclaration": true }
        }))
        .expect("references");

    files.sort();
    assert_eq!(
        files,
        [create_uri("launcher.src"), create_uri("save_slots.src")]
    );
    assert!(
        client
            .messages
            .iter()
            .any(|message| message.starts_with("Not renamed: 1 possible uses")),
        "{:?}",
        client.messages
    );
    assert_eq!(references.len(), 3);
}

#[test]
fn should_describe_names_passed_with_their_map_apart_from_possible_uses() {
    let source = "Log = {}\nLog.read = 1\nget = function(owner, name)\n  return owner[name]\nend function\nget(Log, \"read\")\n";
    let rename = |change_annotations: bool| {
        let mut client = Client::new(&[("main.src", source)]);

        client.change_annotations = change_annotations;
        client.initialize();
        client.open("main.src", source);

        let edit = client
            .request_value(
                lsp::RenameRequest::METHOD.as_str(),
                json!({
                    "textDocument": { "uri": create_uri("main.src") },
                    "position": { "line": 1, "character": 5 },
                    "newName": "look"
                }),
            )
            .expect("an edit");

        (client, edit)
    };
    let (_, edit) = rename(true);

    assert_eq!(
        list_document_edits(&edit),
        [
            (create_uri("main.src"), 1, None),
            (create_uri("main.src"), 5, Some("passed-name".to_owned())),
        ]
    );
    assert!(
        edit["changeAnnotations"].get("possible-use").is_none(),
        "{edit}"
    );

    let (client, _) = rename(false);

    assert!(
        client.messages.iter().any(|message| message
            .starts_with("Not renamed: 1 names passed with their map to a function")),
        "{:?}",
        client.messages
    );
}

#[test]
fn should_list_possible_references_apart_for_a_client_that_asks_for_them() {
    let list_files = |locations: Vec<lsp::Location>| -> Vec<String> {
        locations
            .into_iter()
            .map(|location| location.uri.0)
            .collect()
    };
    let position = Client::create_position_params("save_slots.src", 6, 12);
    let mut client = Client::new(&SLOT_FILES);

    client.possible_references = true;
    client.initialize();
    client.open("save_slots.src", SLOT_FILES[0].1);

    let possible = client.request::<PossibleReferences>(position.clone());
    let references = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": position["textDocument"],
            "position": position["position"],
            "context": { "includeDeclaration": true }
        }))
        .expect("references");

    assert_eq!(
        list_files(references),
        [create_uri("launcher.src"), create_uri("save_slots.src")]
    );
    assert_eq!(list_files(possible), [create_uri("main.src")]);
}

#[test]
fn should_refuse_to_rename_to_a_name_that_is_taken() {
    let mut client = create_project_with_slots(true);
    let error = client
        .request_value(lsp::RenameRequest::METHOD.as_str(), rename_delete("create"))
        .expect_err("a refusal");

    assert!(
        error.message.contains("\"create\" is already defined at")
            && error.message.ends_with("save_slots.src:2."),
        "{}",
        error.message
    );
}

#[test]
fn should_refuse_to_rename_to_an_invalid_name() {
    let mut client = create_project_with_greet_rename();

    client.request::<lsp::RenameRequest>(rename_greet("welcome"));

    let error = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            rename_greet("not valid"),
        )
        .expect_err("an invalid name");

    assert!(error.message.contains("not valid"), "{}", error.message);
}

#[test]
fn should_go_to_the_definition_in_an_include() {
    let mut client = create_project_with_open_main();

    let definition =
        client.request::<lsp::DefinitionRequest>(Client::create_position_params("main.src", 1, 11));

    let Some(lsp::DefinitionResponse::Definition(lsp::Definition::LocationList(locations))) =
        definition
    else {
        panic!("a definition");
    };

    assert_eq!(locations[0].uri.0, create_uri("lib/greet.src"));
    assert_eq!(locations[0].range.start, create_lsp_position(3, 0));
}

#[test]
fn should_link_the_complete_import_path_to_its_file() {
    let mut client = create_project_with_definition_links();

    let definition =
        client.request::<lsp::DefinitionRequest>(Client::create_position_params("main.src", 0, 14));

    let Some(lsp::DefinitionResponse::DefinitionLinkList(links)) = definition else {
        panic!("definition links");
    };
    let origin = links[0].origin_selection_range.expect("an origin");

    assert_eq!(links[0].target_uri.0, create_uri("lib/greet.src"));
    assert_eq!(
        (origin.start, origin.end),
        (create_lsp_position(0, 10), create_lsp_position(0, 23))
    );
}

#[test]
fn should_fold_comments_and_function_bodies() {
    let mut client = create_project_with_open_main();

    let folds = client
        .request::<lsp::FoldingRangeRequest>(
            json!({ "textDocument": { "uri": create_uri("lib/greet.src") } }),
        )
        .expect("folding ranges");
    let folds: Vec<_> = folds
        .iter()
        .map(|fold| (fold.start_line, fold.end_line, fold.kind.clone()))
        .collect();

    assert_eq!(
        folds,
        [(0, 2, Some(lsp::FoldingRangeKind::Comment)), (3, 4, None)]
    );
}

#[test]
fn should_select_from_a_name_out_to_its_statement() {
    let mut client = create_project_with_open_main();

    let selections = client
        .request::<lsp::SelectionRangeRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "positions": [{ "line": 1, "character": 12 }]
        }))
        .expect("selection ranges");
    let mut ranges = Vec::new();
    let mut selection = Some(&selections[0]);

    while let Some(current_range) = selection {
        ranges.push((current_range.range.start, current_range.range.end));
        selection = current_range.parent.as_deref();
    }

    assert_eq!(
        ranges[0],
        (create_lsp_position(1, 10), create_lsp_position(1, 15))
    );
    assert_eq!(
        ranges[ranges.len() - 2],
        (create_lsp_position(1, 0), create_lsp_position(1, 22))
    );
}

#[test]
fn should_send_inlay_hints() {
    let mut client = create_project_with_open_main();

    let hints = inlay_hints(&mut client);

    assert_eq!(
        hints,
        [
            (create_lsp_position(1, 7), ": string".to_owned()),
            (create_lsp_position(1, 16), "name:".to_owned()),
            (create_lsp_position(2, 6), "s:".to_owned()),
        ]
    );
}

#[test]
fn should_leave_out_inlay_hints_the_settings_turn_off() {
    let settings = json!({ "inlayHints": { "variableTypes": false } });
    let mut client =
        Client::with_settings(&[("lib/greet.src", LIBRARY), ("main.src", MAIN)], settings);

    client.open("main.src", MAIN);

    assert_eq!(
        inlay_hints(&mut client),
        [
            (create_lsp_position(1, 16), "name:".to_owned()),
            (create_lsp_position(2, 6), "s:".to_owned()),
        ]
    );
}

#[test]
fn should_go_to_the_type_definition_of_a_map() {
    let source = "m = {\"a\": 1}\nprint m\n";
    let mut client = Client::start(&[("main.src", source)]);

    client.open("main.src", source);

    let definition = client
        .request::<lsp::TypeDefinitionRequest>(Client::create_position_params("main.src", 1, 6));
    let Some(lsp::TypeDefinitionResponse::Definition(lsp::Definition::LocationList(locations))) =
        definition
    else {
        panic!("a type definition");
    };

    assert_eq!(locations[0].range.start, create_lsp_position(0, 4));
}

#[test]
fn should_show_and_present_tag_colors() {
    let source = "print \"<color=#FF8000>a</color>\"\n";
    let mut client = Client::start(&[("main.src", source)]);

    client.open("main.src", source);

    let colors = client.request::<lsp::DocumentColorRequest>(
        json!({ "textDocument": { "uri": create_uri("main.src") } }),
    );
    let presentations = client.request::<lsp::ColorPresentationRequest>(json!({
        "textDocument": { "uri": create_uri("main.src") },
        "color": { "red": 0.0, "green": 1.0, "blue": 0.0, "alpha": 0.5 },
        "range": colors[0].range
    }));

    assert_eq!(colors.len(), 1);
    assert_eq!(colors[0].range.start, create_lsp_position(0, 14));
    assert_eq!(presentations[0].label, "#00FF0080");
}

#[test]
fn should_highlight_every_use_of_a_variable() {
    let mut client = create_project_with_open_main();
    let highlights = client
        .request::<lsp::DocumentHighlightRequest>(Client::create_position_params("main.src", 1, 1))
        .expect("highlights");

    assert_eq!(highlights.len(), 2, "message is assigned and printed");
}

#[test]
fn should_help_with_the_signature_of_an_included_function() {
    let mut client = create_project_with_open_main();
    let help = client
        .request::<lsp::SignatureHelpRequest>(Client::create_position_params("main.src", 1, 16))
        .expect("signature help");

    assert!(
        help.signatures[0].label.contains("name: string"),
        "{}",
        help.signatures[0].label
    );
}

#[test]
fn should_help_with_the_signature_inside_a_string_argument() {
    let mut client = create_project_with_open_main();
    let help = client
        .request::<lsp::SignatureHelpRequest>(Client::create_position_params("main.src", 1, 18))
        .expect("signature help");

    assert!(
        help.signatures[0].label.contains("name: string"),
        "{}",
        help.signatures[0].label
    );
}

#[test]
fn should_find_workspace_symbols_by_a_fuzzy_query() {
    let mut client = create_project_with_open_main();
    let symbols = client
        .request_value(
            lsp::WorkspaceSymbolRequest::METHOD.as_str(),
            json!({ "query": "grt" }),
        )
        .expect("symbols");
    let symbols: Vec<lsp::WorkspaceSymbol> =
        serde_json::from_value(symbols).expect("workspace symbols");
    let names: Vec<(&str, &str)> = symbols
        .iter()
        .map(|symbol| {
            let lsp::WorkspaceSymbolLocation::Location(location) = &symbol.location else {
                panic!("a location");
            };

            (
                symbol.base_symbol_information.name.as_str(),
                location.uri.0.as_str(),
            )
        })
        .collect();

    assert_eq!(names, [("greet", create_uri("lib/greet.src").as_str())]);
}

#[test]
fn should_offer_quick_fixes_including_the_defining_file() {
    let mut client = create_project();

    client.open("other.src", "print greet(\"x\")\n");

    let actions = client
        .request::<lsp::CodeActionRequest>(json!({
            "textDocument": { "uri": create_uri("other.src") },
            "range": { "start": { "line": 0, "character": 6 }, "end": { "line": 0, "character": 11 } },
            "context": { "diagnostics": [] }
        }))
        .expect("actions");
    let titles: Vec<String> = actions
        .into_iter()
        .map(|action| match action {
            lsp::CodeActionResponse::CodeAction(action) => action.title,
            lsp::CodeActionResponse::Command(command) => command.title,
        })
        .collect();

    assert_eq!(
        titles,
        [
            "Add #include \"lib/greet.src\";",
            "Add import_code(\"lib/greet.src\")",
            "Ignore \"unresolved-reference\" on this line",
            "Ignore \"unresolved-reference\" in this file"
        ]
    );
}

#[test]
fn should_format_with_the_beautify_settings() {
    let mut client = Client::with_settings(
        &[],
        json!({ "source": { "format": { "indentation": "Whitespace", "indentationSpaces": 2 } } }),
    );

    client.open("main.src", "if true then\nprint 1\nend if");

    let edits = client
        .request::<lsp::DocumentFormattingRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "options": { "tabSize": 2, "insertSpaces": true }
        }))
        .expect("edits");

    assert_eq!(edits.len(), 1);
    assert!(
        edits[0].new_text.contains("\n  print 1"),
        "{:?}",
        edits[0].new_text
    );
    assert_eq!(edits[0].range.end, create_lsp_position(2, 6));
}

#[test]
fn should_format_without_rewriting_greybel_syntax() {
    let mut client = Client::start(&[]);
    let source = "x = 1\nx += 2\ny = 6 | 3\nf = function(a = [])\n\treturn a\nend function\ndebugger\nprint #line\ns = \"a\nb\"\nn = 0xFF + 1_000";

    client.open("main.src", source);

    let edits = client
        .request::<lsp::DocumentFormattingRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "options": { "tabSize": 2, "insertSpaces": true }
        }))
        .expect("edits");

    assert_eq!(edits, Vec::new(), "formatted text equals the source");
}

#[test]
fn should_format_without_removing_comments() {
    let mut client = Client::start(&[]);

    client.open(
        "main.src",
        "// head\nx=1 // one\nif x then // condition\n// inside\nprint(1) // print\nend if // end\n",
    );

    let edits = client
        .request::<lsp::DocumentFormattingRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "options": { "tabSize": 4, "insertSpaces": false }
        }))
        .expect("edits");

    assert_eq!(edits.len(), 1);
    assert_eq!(
        edits[0].new_text,
        "// head\nx = 1 // one\nif x then // condition\n\t// inside\n\tprint 1 // print\nend if // end\n"
    );
}

#[test]
fn should_format_a_document_with_comments_in_every_position_without_edits() {
    let mut client = Client::start(&[]);
    let source = "// header\n\nm = { // after open brace\n\t\"a\": 1, // after entry\n\t// between entries\n\t\"b\": [ // nested\n\t\t2,\n\t\t// before nested close\n\t],\n} // after close brace\nl = [\n\t1, // after one\n\t2,\n] // after close bracket\nwhile l.len > 3 // after while\n\tl.pop // in loop\n\t// end of loop body\nend while // after end while\nif l then print \"one-line\" // after one-line if\n// final comment\n";

    client.open("main.src", source);

    let edits = client
        .request::<lsp::DocumentFormattingRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "options": { "tabSize": 4, "insertSpaces": false }
        }))
        .expect("edits");

    assert_eq!(edits, Vec::new(), "formatted text equals the source");
}

#[test]
fn should_format_comments_of_a_literal_to_its_entries() {
    let mut client = Client::start(&[]);

    client.open(
        "main.src",
        "x = 1 // one\nm = { // open\n\"a\": 1, // a\n// between\n\"b\": 2}\nprint(x, // first\nm)",
    );

    let edits = client
        .request::<lsp::DocumentFormattingRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "options": { "tabSize": 4, "insertSpaces": false }
        }))
        .expect("edits");

    assert_eq!(edits.len(), 1);
    assert_eq!(
        edits[0].new_text,
        "x = 1 // one\nm = { // open\n\t\"a\": 1, // a\n\t// between\n\t\"b\": 2,\n}\nprint x, m // first"
    );
}

#[test]
fn should_not_format_a_document_with_syntax_errors() {
    let mut client = Client::start(&[]);

    client.open("main.src", "if true then\nprint 1\n");

    let edits = client.request::<lsp::DocumentFormattingRequest>(json!({
        "textDocument": { "uri": create_uri("main.src") },
        "options": { "tabSize": 2, "insertSpaces": true }
    }));

    assert_eq!(edits, None, "a partly parsed document isn't rewritten");
}

#[test]
fn should_rename_and_find_an_exported_class_through_named_imports_in_closed_files() {
    const LEVEL: &str = "export class Level\nend class\n";
    const HERO: &str = "#import {Level} from \"level.src\"\nstep = function(level: Level)\nend function\nl = Level.create\n";
    let mut client = Client::start(&[("lib/level.src", LEVEL), ("lib/hero.src", HERO)]);

    client.open("lib/level.src", LEVEL);

    let edit = client
        .request::<lsp::RenameRequest>(json!({
            "textDocument": { "uri": create_uri("lib/level.src") },
            "position": { "line": 0, "character": 14 },
            "newName": "Zone"
        }))
        .expect("an edit");
    let references = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": { "uri": create_uri("lib/level.src") },
            "position": { "line": 0, "character": 14 },
            "context": { "includeDeclaration": true }
        }))
        .expect("references");
    let mut edits: Vec<(String, u32, u32, String)> = edit
        .changes
        .expect("changes")
        .into_iter()
        .flat_map(|(uri, edits)| {
            edits.into_iter().map(move |edit| {
                (
                    uri.0.clone(),
                    edit.range.start.line,
                    edit.range.start.character,
                    edit.new_text,
                )
            })
        })
        .collect();
    let mut places: Vec<(String, u32, u32)> = references
        .into_iter()
        .map(|location| {
            (
                location.uri.0,
                location.range.start.line,
                location.range.start.character,
            )
        })
        .collect();
    let (hero, level) = (create_uri("lib/hero.src"), create_uri("lib/level.src"));

    edits.sort();
    places.sort();

    assert_eq!(
        edits,
        [
            (hero.clone(), 0, 9, "Zone".to_owned()),
            (hero.clone(), 1, 23, "Zone".to_owned()),
            (hero.clone(), 3, 4, "Zone".to_owned()),
            (level.clone(), 0, 13, "Zone".to_owned()),
        ]
    );
    assert_eq!(
        places,
        [
            (hero.clone(), 0, 9),
            (hero.clone(), 1, 23),
            (hero, 3, 4),
            (level, 0, 13)
        ]
    );
}

#[test]
fn should_rename_and_find_a_method_with_its_override() {
    const ANIMALS: &str = "class Animal\n  sound()\n    return \"...\"\n  end function\n  announce()\n    return self.sound\n  end function\nend class\nclass Dog extends Animal\n  sound()\n    return \"woof\"\n  end function\nend class\nprint Dog.create.announce\nprint Animal.create.announce\n";
    let mut client = Client::start(&[("main.src", ANIMALS)]);

    client.open("main.src", ANIMALS);

    let edit = client
        .request::<lsp::RenameRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "position": { "line": 9, "character": 3 },
            "newName": "noise"
        }))
        .expect("an edit");
    let references = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "position": { "line": 1, "character": 3 },
            "context": { "includeDeclaration": true }
        }))
        .expect("references");
    let mut edits: Vec<(u32, u32)> = edit
        .changes
        .expect("changes")
        .into_values()
        .flatten()
        .map(|edit| (edit.range.start.line, edit.range.start.character))
        .collect();
    let mut places: Vec<(u32, u32)> = references
        .into_iter()
        .map(|location| (location.range.start.line, location.range.start.character))
        .collect();

    edits.sort_unstable();
    places.sort_unstable();

    assert_eq!(edits, [(1, 2), (5, 16), (9, 2)]);
    assert_eq!(places, [(1, 2), (5, 16), (9, 2)]);
}

#[test]
fn should_rename_and_find_the_methods_that_one_call_reaches() {
    const TALK: &str = "class Cat\n  describe()\n    return \"mew\"\n  end function\nend class\nclass Robot\n  describe()\n    return \"beep\"\n  end function\nend class\ntalk = function(thing)\n  return thing.describe\nend function\nprint talk(Cat.create)\nprint talk(Robot.create)\n";
    let mut client = Client::start(&[("main.src", TALK)]);

    client.open("main.src", TALK);

    let edit = client
        .request::<lsp::RenameRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "position": { "line": 1, "character": 3 },
            "newName": "meow"
        }))
        .expect("an edit");
    let references = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "position": { "line": 6, "character": 3 },
            "context": { "includeDeclaration": true }
        }))
        .expect("references");
    let mut edits: Vec<(u32, u32)> = edit
        .changes
        .expect("changes")
        .into_values()
        .flatten()
        .map(|edit| (edit.range.start.line, edit.range.start.character))
        .collect();
    let mut places: Vec<(u32, u32)> = references
        .into_iter()
        .map(|location| (location.range.start.line, location.range.start.character))
        .collect();

    edits.sort_unstable();
    places.sort_unstable();

    assert_eq!(edits, [(1, 2), (6, 2), (11, 15)]);
    assert_eq!(places, [(1, 2), (6, 2), (11, 15)]);
}

#[test]
fn should_refuse_to_rename_a_method_whose_use_also_calls_a_builtin_method() {
    const STACK: &str = "class Stack\n  push(value)\n    return value\n  end function\nend class\nadd = function(target, value)\n  target.push(value)\nend function\nadd(Stack.create, 1)\nadd([], 2)\n";
    let mut client = Client::start(&[("main.src", STACK)]);

    client.open("main.src", STACK);

    let error = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 1, "character": 3 },
                "newName": "add"
            }),
        )
        .expect_err("a refusal");

    assert_eq!(
        error.message,
        format!(
            "Can't rename: `target.push` at {}:7 also calls the list method `push`.",
            create_label("main.src")
        )
    );
}

#[test]
fn should_find_and_rename_uses_in_unreachable_files() {
    const MAIN: &str = "class Character\n  equipped(kind)\n    return kind\n  end function\nend class\ndescribe = function(who)\n  return who.equipped(\"weapon\")\nend function\nprint describe(Character.create)\n";
    const POTION: &str =
        "export coat = function(owner)\n  return owner.equipped(\"weapon\")\nend function\n";
    const HELPERS: &str =
        "weapon = function(holder)\n  return holder.equipped(\"weapon\")\nend function\n";
    let mut client = Client::new(&[
        ("main.src", MAIN),
        ("potion.src", POTION),
        ("helpers.src", HELPERS),
    ]);

    client.change_annotations = true;
    client.initialize();
    client.open("main.src", MAIN);

    let references = client
        .request::<lsp::ReferencesRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "position": { "line": 1, "character": 3 },
            "context": { "includeDeclaration": true }
        }))
        .expect("references");
    let edit = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 1, "character": 3 },
                "newName": "worn"
            }),
        )
        .expect("an edit");
    let mut places: Vec<(String, u32, u32)> = references
        .into_iter()
        .map(|location| {
            (
                location.uri.0,
                location.range.start.line,
                location.range.start.character,
            )
        })
        .collect();

    places.sort();

    assert_eq!(
        places,
        [
            (create_uri("helpers.src"), 1, 16),
            (create_uri("main.src"), 1, 2),
            (create_uri("main.src"), 6, 13),
            (create_uri("potion.src"), 1, 15),
        ]
    );
    assert_eq!(
        list_document_edits(&edit),
        [
            (
                create_uri("helpers.src"),
                1,
                Some("possible-use".to_owned())
            ),
            (create_uri("main.src"), 1, None),
            (create_uri("main.src"), 6, None),
            (create_uri("potion.src"), 1, Some("possible-use".to_owned())),
        ]
    );
}

#[test]
fn should_find_implementations_of_a_class_and_its_method() {
    const ANIMAL: &str =
        "export class Animal\n  sound()\n    return \"...\"\n  end function\nend class\n";
    const DOG: &str = "#import {Animal} from \"animal.src\"\nexport class Dog extends Animal\n  sound()\n    return \"woof\"\n  end function\nend class\n";
    let mut client = Client::start(&[("lib/animal.src", ANIMAL), ("lib/dog.src", DOG)]);

    client.open("lib/animal.src", ANIMAL);

    let implementation = client.request::<lsp::ImplementationRequest>(
        Client::create_position_params("lib/animal.src", 0, 13),
    );
    let Some(lsp::ImplementationResponse::Definition(lsp::Definition::LocationList(classes))) =
        implementation
    else {
        panic!("an implementation");
    };

    assert_eq!(classes.len(), 1);
    assert_eq!(classes[0].uri.0, create_uri("lib/dog.src"));
    assert_eq!(classes[0].range.start, create_lsp_position(1, 13));

    let method = client.request::<lsp::ImplementationRequest>(Client::create_position_params(
        "lib/animal.src",
        1,
        2,
    ));
    let Some(lsp::ImplementationResponse::Definition(lsp::Definition::LocationList(overrides))) =
        method
    else {
        panic!("a method implementation");
    };

    assert_eq!(overrides.len(), 1);
    assert_eq!(overrides[0].uri.0, create_uri("lib/dog.src"));
    assert_eq!(overrides[0].range.start, create_lsp_position(2, 2));
}

#[test]
fn should_give_no_implementation_for_a_method_nothing_overrides() {
    const ANIMAL: &str =
        "export class Animal\n  sound()\n    return \"...\"\n  end function\nend class\n";
    let mut client = Client::start(&[("main.src", ANIMAL)]);

    client.open("main.src", ANIMAL);

    let implementation = client
        .request::<lsp::ImplementationRequest>(Client::create_position_params("main.src", 1, 2));

    assert_eq!(implementation, None);
}

#[test]
fn should_prepare_and_walk_the_type_hierarchy_of_a_declared_type() {
    const SHAPE: &str = "// @vtype Shape\n// @property {number} sides\n";
    const SQUARE: &str = "#include \"lib/shape.src\"\n// @vtype Square\n// @extends Shape\n// @property {number} side\n\n// @define {Square}\nbox = {}\nprint box.side\n";
    let mut client = Client::start(&[("lib/shape.src", SHAPE), ("main.src", SQUARE)]);

    client.open("main.src", SQUARE);

    let items = client
        .request::<lsp::TypeHierarchyPrepareRequest>(Client::create_position_params(
            "main.src", 1, 11,
        ))
        .expect("a type hierarchy item");

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Square");

    let supertypes = client
        .request::<lsp::TypeHierarchySupertypesRequest>(json!({ "item": items[0] }))
        .expect("a supertype");

    assert_eq!(supertypes.len(), 1);
    assert_eq!(supertypes[0].name, "Shape");
    assert_eq!(supertypes[0].uri.0, create_uri("lib/shape.src"));

    let subtypes = client
        .request::<lsp::TypeHierarchySubtypesRequest>(json!({ "item": supertypes[0] }))
        .expect("a subtype");

    assert_eq!(subtypes.len(), 1);
    assert_eq!(subtypes[0].name, "Square");
    assert_eq!(subtypes[0].uri.0, create_uri("main.src"));
}

#[test]
fn should_link_hover_complete_and_fold_include_once_paths() {
    let main = "#include_once \"lib/greet.src\"\n//include_once \"lib/greet.src\"\n#include_once \"lib/\"\nprint greet(\"you\")\n";
    let mut client = Client::new(&[("lib/greet.src", LIBRARY), ("main.src", main)]);

    client.definition_links = true;
    client.initialize();
    client.open("main.src", main);

    for line in [0, 1] {
        let definition = client.request::<lsp::DefinitionRequest>(Client::create_position_params(
            "main.src", line, 20,
        ));
        let Some(lsp::DefinitionResponse::DefinitionLinkList(links)) = definition else {
            panic!("definition links on line {line}");
        };

        assert_eq!(links[0].target_uri.0, create_uri("lib/greet.src"), "{line}");
    }

    let hover: Option<lsp::Hover> =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 0, 20));
    let lsp::Contents::MarkupContent(content) = hover.expect("a hover").contents else {
        panic!("markup");
    };

    assert!(
        content.value.contains("Import statement for lib/greet.src"),
        "{}",
        content.value
    );

    let completion = client.completion("main.src", 2, 19, "lib/greet.src");

    assert_eq!(completion.kind, Some(lsp::CompletionItemKind::File));

    let folds = client
        .request::<lsp::FoldingRangeRequest>(
            json!({ "textDocument": { "uri": create_uri("main.src") } }),
        )
        .expect("folding ranges");

    assert_eq!(
        folds
            .iter()
            .map(|fold| (fold.start_line, fold.end_line, fold.kind.clone()))
            .collect::<Vec<_>>(),
        [(0, 2, Some(lsp::FoldingRangeKind::Imports))]
    );
}

#[test]
fn should_follow_call_hierarchy_items_from_a_member_to_its_callers() {
    let source = "App = {}\nApp.format = function(x)\n  return x\nend function\nApp.reset = function\nend function\nApp.reset\nApp.format(1)\n";
    let main = "run = function\n  return 1\nend function\nrun\n";
    let mut client = Client::start(&[("app.src", source), ("main.src", main)]);

    client.open("app.src", source);
    client.open("main.src", main);

    let mut incoming_calls = |path: &str, line: u32, character: u32| {
        let items = client
            .request::<lsp::CallHierarchyPrepareRequest>(Client::create_position_params(
                path, line, character,
            ))
            .expect("items");

        client
            .request::<lsp::CallHierarchyIncomingCallsRequest>(json!({ "item": items[0] }))
            .expect("calls")
    };

    let calls = incoming_calls("app.src", 1, 5);

    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].from_ranges.len(), 1);
    assert_eq!(calls[0].from_ranges[0].start, create_lsp_position(7, 4));

    let calls = incoming_calls("main.src", 0, 1);

    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].from.kind, lsp::SymbolKind::File);

    let file = json!({ "item": calls[0].from });
    let callers = client
        .request::<lsp::CallHierarchyIncomingCallsRequest>(file.clone())
        .expect("calls");
    let callees = client
        .request::<lsp::CallHierarchyOutgoingCallsRequest>(file)
        .expect("calls");

    assert!(
        callers.is_empty(),
        "the file's first function stands at the position of its item: {callers:?}"
    );
    assert!(callees.is_empty(), "{callees:?}");
}

#[test]
fn should_allow_renaming_a_local_to_a_name_used_as_a_member_or_builtin_elsewhere() {
    let member_case =
        "obj = {\"time\": 1}\nprint obj.time\nf = function()\n  x = 1\n  return x\nend function\n";
    let mut client = Client::start(&[("main.src", member_case)]);

    client.open("main.src", member_case);

    let edit = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 3, "character": 2 },
                "newName": "time"
            }),
        )
        .expect("renaming a local to a member name should succeed");

    assert_eq!(
        edit["changes"][create_uri("main.src")]
            .as_array()
            .map(Vec::len),
        Some(2)
    );

    let other_fn_case = "other = function()\n  return str(1)\nend function\nf = function()\n  x = 1\n  return x\nend function\n";
    let mut client = Client::start(&[("main.src", other_fn_case)]);

    client.open("main.src", other_fn_case);

    let edit = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 4, "character": 2 },
                "newName": "str"
            }),
        )
        .expect("renaming a local to a builtin called only in another function should succeed");

    assert_eq!(
        edit["changes"][create_uri("main.src")]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
}

#[test]
fn should_allow_renaming_a_local_to_an_unused_global_and_global_accessed_via_globals() {
    let unused_global_case = "count = 1\nf = function()\n  x = 2\n  return x\nend function\n";
    let mut client = Client::start(&[("main.src", unused_global_case)]);

    client.open("main.src", unused_global_case);

    let edit = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 2, "character": 2 },
                "newName": "count"
            }),
        )
        .expect("renaming a local to an unused global should succeed");

    assert_eq!(
        edit["changes"][create_uri("main.src")]
            .as_array()
            .map(Vec::len),
        Some(2)
    );

    let qualified_global_case =
        "total = 1\nf = function()\n  other = 2\n  return globals.total + other\nend function\n";
    let mut client = Client::start(&[("main.src", qualified_global_case)]);

    client.open("main.src", qualified_global_case);

    let edit = client
        .request_value(
            lsp::RenameRequest::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("main.src") },
                "position": { "line": 0, "character": 0 },
                "newName": "other"
            }),
        )
        .expect("renaming a global accessed via globals.total should not collide with a local");

    assert_eq!(
        edit["changes"][create_uri("main.src")]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
}

#[test]
fn should_allow_renaming_a_module_exports_member_to_a_builtin_or_local_name() {
    let lib = "export dummy = 1\nmodule.exports.foo = 2\n";
    let main = "#import lib from \"lib.src\"\nf = function()\n  bar = str(1)\n  return lib.foo + bar\nend function\n";
    let mut client = Client::start(&[("lib.src", lib), ("main.src", main)]);

    client.open("main.src", main);

    for new_name in ["str", "bar"] {
        let edit = client
            .request_value(
                lsp::RenameRequest::METHOD.as_str(),
                json!({
                    "textDocument": { "uri": create_uri("main.src") },
                    "position": { "line": 3, "character": 13 },
                    "newName": new_name
                }),
            )
            .unwrap_or_else(|error| {
                panic!("renaming lib.foo to {new_name} should succeed: {error:?}")
            });

        assert_eq!(
            edit["changes"][create_uri("lib.src")]
                .as_array()
                .map(Vec::len),
            Some(1),
            "{new_name}: {edit}"
        );
        assert_eq!(
            edit["changes"][create_uri("main.src")]
                .as_array()
                .map(Vec::len),
            Some(1),
            "{new_name}: {edit}"
        );
    }
}
