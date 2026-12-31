use greybel_lsp::FileRead;
use greybel_lsp::types::{self as lsp, Request as _};
use serde_json::json;

use crate::support::{
    Client, MAIN, change_after_emoji, create_client_with_edit_during_read, create_insertion,
    create_lsp_position, create_project, create_project_with_defined_reference,
    create_project_with_emoji, create_project_with_missing_reference,
    create_project_without_new_diagnostics, create_uri,
};

#[test]
fn should_report_an_unresolved_reference_on_open() {
    let mut client = create_project();

    client.open("main.src", "print missing\n");

    assert_eq!(client.collect_codes("main.src"), ["unresolved-reference"]);

    let diagnostic = &client.diagnostics[&create_uri("main.src")][0];

    assert_eq!(
        diagnostic.range,
        lsp::Range {
            start: create_lsp_position(0, 6),
            end: create_lsp_position(0, 13),
        }
    );
    assert_eq!(diagnostic.source.as_deref(), Some("greybel"));
}

#[test]
fn should_clear_diagnostics_after_an_edit_fixing_them() {
    let mut client = create_project_with_missing_reference();

    client.change("main.src", 2, &create_insertion(0, 0, "missing = 1\n"));
    assert!(client.collect_codes("main.src").is_empty());
}

#[test]
fn should_not_send_unchanged_diagnostics_again() {
    let mut client = create_project_with_defined_reference();
    let published_count = client.published_uris.len();

    client.change("main.src", 3, &create_insertion(1, 13, " "));
    assert_eq!(
        client.published_uris.len(),
        published_count,
        "unchanged diagnostics are not sent again"
    );
}

#[test]
fn should_clear_diagnostics_on_close() {
    let mut client = create_project_without_new_diagnostics();

    client.close("main.src");
    assert!(client.collect_codes("main.src").is_empty());
}

#[test]
fn should_take_the_files_content_again_once_its_document_closes() {
    let mut client = create_project();

    client.open("lib/greet.src", "// No greet any more.\n");
    client.open("main.src", MAIN);
    assert_eq!(client.collect_codes("main.src"), ["unresolved-reference"]);

    client.close("lib/greet.src");
    client.change("main.src", 2, &json!([{ "text": MAIN }]));

    assert!(
        client.collect_codes("main.src").is_empty(),
        "the file's own greet is back: {:?}",
        client.collect_codes("main.src")
    );
}

#[test]
fn should_count_utf16_units_in_incremental_changes() {
    let mut client = create_project_with_emoji();

    change_after_emoji(&mut client);

    let symbols = client.document_symbols("main.src");

    assert_eq!(symbols[0].range.end, create_lsp_position(0, 9));
}

#[test]
fn should_report_nothing_after_a_change_counted_in_utf16_units() {
    let mut client = create_project_with_emoji();

    change_after_emoji(&mut client);
    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.diagnostics
    );
}

#[test]
fn should_keep_an_edit_arriving_while_files_are_read() {
    let mut client = create_client_with_edit_during_read();

    client.release_reads();
    assert!(
        client.collect_codes("main.src").is_empty(),
        "{:?}",
        client.collect_codes("main.src")
    );
}

#[test]
fn should_analyze_the_edited_text_not_a_read() {
    let mut client = create_client_with_edit_during_read();

    client.release_reads();

    let symbols = client.document_symbols("main.src");

    assert_eq!(symbols.len(), 1, "the edited text, not a read, is analyzed");
}

#[test]
fn should_check_documents_in_the_dialect_the_server_was_started_with() {
    let mut client = Client::with_dialect(&[], "miniscript");

    client.open("game.ms", "print get_shell\nprint typeof(1)\n");
    assert_eq!(
        client.collect_codes("game.ms"),
        ["unresolved-reference", "unresolved-reference"],
        "neither is MiniScript's"
    );
    assert!(
        client
            .requests
            .iter()
            .all(|method| method != FileRead::METHOD.as_str())
    );
}

#[test]
fn should_check_a_document_in_the_servers_dialect_whatever_its_language() {
    let mut client = Client::start(&[]);

    client.open_as("game.ms", "print get_shell\n", "miniscript");

    assert_eq!(client.collect_codes("game.ms"), Vec::<String>::new());
}

#[test]
fn should_report_a_thousand_diagnostics_and_count_the_others() {
    let text = (0..1200)
        .map(|index| format!("print missing{index}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut client = Client::start(&[]);

    client.open("main.src", &text);

    let diagnostics = &client.diagnostics[&create_uri("main.src")];
    let last = diagnostics.last().expect("a diagnostic");

    assert_eq!(diagnostics.len(), 1001);
    assert_eq!(
        last.message,
        lsp::Message::String("200 more problems in this file".to_owned())
    );
    assert_eq!(last.code, None);
}
