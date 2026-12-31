use greybel_lsp::FileSearch;
use greybel_lsp::types::{self as lsp, ErrorCodes, Request as _};
use serde_json::json;

use crate::support::{
    Client, create_client_after_shutdown, create_client_after_unknown_method,
    create_client_before_initialize,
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
