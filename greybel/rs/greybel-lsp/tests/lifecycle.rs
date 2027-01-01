use greybel_lsp::types::{self as lsp, ErrorCodes, LspErrorCodes, Request as _};
use greybel_lsp::{FileSearch, ImportSearch};
use serde_json::json;

use crate::support::{
    Client, create_cancellation, create_client_after_shutdown, create_client_after_unknown_method,
    create_client_before_initialize, create_initialized, create_uri,
};

#[test]
fn should_refuse_requests_before_initialize() {
    let mut client = Client::new(&[]);
    let error = client
        .request_value(
            lsp::HoverRequest::METHOD.as_str(),
            Client::create_position_params("main.src", 0, 0),
        )
        .expect_err("not initialized");

    assert_eq!(error.code, ErrorCodes::ServerNotInitialized);
}

#[test]
fn should_refuse_to_initialize_in_an_unknown_dialect() {
    let mut client = Client::new(&[]);

    client.options = json!({ "dialect": "lua" });

    let error = client.try_initialize().expect_err("an unknown dialect");

    assert_eq!(
        (error.code, error.message.as_str()),
        (
            ErrorCodes::InvalidParams,
            "Invalid initialization options: `dialect` at line 1, column 12: `lua` isn't a member of `Dialect`; the members are `miniscript`, `greybel`, `greyscript`"
        )
    );
}

#[test]
fn should_read_empty_initialization_options_as_the_defaults() {
    let mut client = Client::new(&[]);

    client.options = json!([]);

    assert!(client.try_initialize().is_ok());
}

#[test]
fn should_announce_its_capabilities_on_initialize() {
    let mut client = create_client_before_initialize();
    let result = client.initialize();
    let capabilities = result.capabilities;

    assert!(capabilities.hover_provider.is_some());
    assert!(capabilities.rename_provider.is_some());
    assert_eq!(
        capabilities.text_document_sync,
        Some(lsp::TextDocumentSync::Options(
            lsp::TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(lsp::TextDocumentSyncKind::Incremental),
                ..lsp::TextDocumentSyncOptions::default()
            }
        ))
    );
    assert_eq!(
        client.requests,
        [
            lsp::ConfigurationRequest::METHOD.as_str(),
            FileSearch::METHOD.as_str(),
            FileSearch::METHOD.as_str()
        ]
    );
}

#[test]
fn should_respond_to_an_unknown_method_with_method_not_found() {
    let mut client = create_client_before_initialize();

    client.initialize();

    let error = client
        .request_value("textDocument/unknown", json!({}))
        .expect_err("unknown");

    assert_eq!(error.code, ErrorCodes::MethodNotFound);
}

#[test]
fn should_not_exit_on_shutdown() {
    let mut client = create_client_after_unknown_method();

    client
        .request_value(
            lsp::ShutdownRequest::METHOD.as_str(),
            serde_json::Value::Null,
        )
        .expect("shuts down");
    assert_eq!(client.server.exit_code(), None);
}

#[test]
fn should_exit_with_zero_after_shutdown() {
    let mut client = create_client_after_shutdown();

    client.notify_value("exit", serde_json::Value::Null);
    assert_eq!(client.server.exit_code(), Some(0));
}

#[test]
fn should_exit_with_one_without_shutdown() {
    let mut client = Client::start(&[]);

    client.notify_value("exit", serde_json::Value::Null);
    assert_eq!(client.server.exit_code(), Some(1), "exit without shutdown");
}

const EARLY_FILES: [(&str, &str); 2] = [
    (
        "bell.src",
        "Bell = {}\nBell.ring = function()\n    return 1\nend function\n",
    ),
    (
        "main.src",
        "#import Bell from \"bell.src\"\nprint(Bell.ring)\n",
    ),
];

#[test]
fn should_answer_a_request_sent_before_the_files_are_found_from_all_of_them() {
    let mut client = Client::new(&EARLY_FILES);

    client.request_initialize().expect("initializes");

    let (references, request) = client.create_request(
        lsp::ReferencesRequest::METHOD.as_str(),
        json!({
            "textDocument": { "uri": create_uri("bell.src") },
            "position": { "line": 1, "character": 6 },
            "context": { "includeDeclaration": true }
        }),
    );

    client.send_batch(vec![create_initialized(), request]);

    let result = client.take_response(&references).expect("references");
    let locations: Vec<lsp::Location> = serde_json::from_value(result).expect("locations");
    let uris: Vec<&str> = locations
        .iter()
        .map(|location| location.uri.0.as_str())
        .collect();

    assert_eq!(uris, [create_uri("bell.src"), create_uri("main.src")]);
}

#[test]
fn should_answer_requests_sent_before_the_files_are_read_as_after() {
    let bell = create_uri("bell.src");
    let requests = [
        (
            lsp::WorkspaceSymbolRequest::METHOD.as_str(),
            json!({ "query": "ring" }),
        ),
        (
            lsp::DefinitionRequest::METHOD.as_str(),
            Client::create_position_params("alarm.src", 0, 12),
        ),
        (
            lsp::TypeDefinitionRequest::METHOD.as_str(),
            Client::create_position_params("alarm.src", 0, 7),
        ),
        (
            lsp::HoverRequest::METHOD.as_str(),
            Client::create_position_params("alarm.src", 0, 12),
        ),
        (
            lsp::PrepareRenameRequest::METHOD.as_str(),
            Client::create_position_params("alarm.src", 0, 12),
        ),
        (
            lsp::WillRenameFilesRequest::METHOD.as_str(),
            json!({ "files": [{ "oldUri": bell, "newUri": create_uri("chime.src") }] }),
        ),
    ];
    let mut client = Client::new(&[
        EARLY_FILES[0],
        (
            "main.src",
            "#include \"bell.src\"\nbell = new Bell\n#include \"alarm.src\"\n",
        ),
        ("alarm.src", "print(bell.ring)\n"),
    ]);

    client.automatic_read_responses = false;
    client.initialize();

    let early_ids = requests.each_ref().map(|(method, params)| {
        let (id, request) = client.create_request(method, params.clone());

        client.send(request);

        id
    });

    // The texts arrive in the order of the paths: `alarm.src` before the files that define `bell`.
    client.automatic_read_responses = true;
    client.release_reads();

    let early = early_ids.map(|id| client.take_response(&id).expect("a result"));
    let late = requests.map(|(method, params)| {
        client
            .request_value(method, params)
            .unwrap_or_else(|error| panic!("{method}: {error}"))
    });

    assert!(late.iter().all(|result| !result.is_null()), "{late:#?}");
    assert_eq!(early, late);
}

#[test]
fn should_answer_waiting_requests_with_an_error_at_shutdown() {
    let hover = (
        lsp::HoverRequest::METHOD.as_str(),
        Client::create_position_params("main.src", 1, 6),
    );
    let imports = (
        ImportSearch::METHOD.as_str(),
        json!({ "uri": create_uri("main.src") }),
    );

    for has_found_files in [false, true] {
        let files: &[(&str, &str)] = if has_found_files { &[] } else { &EARLY_FILES };
        let mut client = Client::new(files);

        client.automatic_read_responses = false;
        client.initialize();

        if has_found_files {
            client.open("main.src", EARLY_FILES[1].1);
        }

        let waiting_ids = [&hover, &imports].map(|(method, params)| {
            let (id, request) = client.create_request(method, params.clone());

            client.send(request);

            id
        });

        client
            .request_value(lsp::ShutdownRequest::METHOD.as_str(), json!(null))
            .expect("shuts down");

        for id in waiting_ids {
            let error = client.take_response(&id).expect_err("closed");

            assert_eq!(error.code, ErrorCodes::InvalidRequest);
        }

        client.release_reads();
        assert!(client.responses.is_empty(), "no second response");
    }
}

#[test]
fn should_answer_requests_when_the_search_for_projects_returns_other_files() {
    let mut client = Client::new(&EARLY_FILES);

    client.ignores_search_patterns = true;
    client.initialize();

    let hover = client
        .request_value(
            lsp::HoverRequest::METHOD.as_str(),
            Client::create_position_params("bell.src", 1, 6),
        )
        .expect("a hover");

    assert!(!hover.is_null());
}

#[test]
fn should_cancel_a_request_that_waits_for_the_files() {
    let mut client = Client::new(&EARLY_FILES);

    client.request_initialize().expect("initializes");

    let (hover, request) = client.create_request(
        lsp::HoverRequest::METHOD.as_str(),
        Client::create_position_params("bell.src", 1, 6),
    );
    let asked = client.server.receive(create_initialized());

    assert!(!asked.is_empty(), "the server asks for its settings");
    assert!(client.server.receive(request).is_empty());

    client.send(create_cancellation(&hover));

    let error = client.take_response(&hover).expect_err("cancelled");

    assert_eq!(
        error.code,
        ErrorCodes::Custom(LspErrorCodes::RequestCancelled.into())
    );
}
