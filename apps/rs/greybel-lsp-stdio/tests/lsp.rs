use serde_json::json;

use crate::support::{
    Session, extract_diagnostic_codes, start_initialized_session, start_session_after_shutdown,
    start_session_with_open_main,
};

#[test]
fn should_initialize_as_greybel_lsp() {
    let mut session = Session::start(env!("CARGO_BIN_EXE_greybel-lsp"));
    let initialize_response = session.initialize();

    assert_eq!(
        initialize_response["result"]["serverInfo"]["name"],
        "greybel-lsp"
    );
}

#[test]
fn should_accept_the_stdio_flag_language_clients_pass() {
    let mut session = Session::start_with(env!("CARGO_BIN_EXE_greybel-lsp"), &["--stdio"]);
    let initialize_response = session.initialize();

    assert_eq!(
        initialize_response["result"]["serverInfo"]["name"],
        "greybel-lsp"
    );
}

#[test]
fn should_report_diagnostics_of_a_project_on_disk() {
    let mut session = start_initialized_session(env!("CARGO_BIN_EXE_greybel-lsp"));
    let notification = session.open_main();

    assert_eq!(
        extract_diagnostic_codes(&notification),
        ["unresolved-reference"],
        "greet comes from disk, nope from nowhere"
    );
}

#[test]
fn should_find_workspace_symbols_on_disk() {
    let mut session = start_session_with_open_main(env!("CARGO_BIN_EXE_greybel-lsp"));
    let symbols = session.request_workspace_symbols("greet");

    assert_eq!(
        symbols["result"][0]["location"]["uri"],
        session.project.uri("lib/greet.src"),
        "the workspace was found on disk"
    );
}

#[test]
fn should_leave_out_the_folders_excluded_by_default() {
    let mut session = start_session_with_open_main(env!("CARGO_BIN_EXE_greybel-lsp"));
    let vendored_symbols = session.request_workspace_symbols("vendored");
    let hidden_symbols = session.request_workspace_symbols("hidden");

    assert_eq!(
        vendored_symbols["result"],
        json!([]),
        "node_modules is excluded"
    );
    assert_eq!(
        hidden_symbols["result"],
        json!([]),
        "dot folders are excluded"
    );
}

#[test]
fn should_find_the_files_of_folders_no_longer_excluded() {
    let mut session = start_session_with_open_main(env!("CARGO_BIN_EXE_greybel-lsp"));

    session.configure(json!({ "source": { "exclude": "**/.config/**" } }));

    let vendored_symbols = session.request_workspace_symbols("vendored");
    let hidden_symbols = session.request_workspace_symbols("hidden");

    assert_eq!(
        vendored_symbols["result"][0]["location"]["uri"],
        session.project.uri("node_modules/dep/vendored.src")
    );
    assert_eq!(hidden_symbols["result"], json!([]));
}

#[test]
fn should_read_the_files_itself() {
    let mut session = start_session_with_open_main(env!("CARGO_BIN_EXE_greybel-lsp"));

    session.request_workspace_symbols("greet");

    let custom_methods: Vec<&String> = session
        .methods
        .iter()
        .filter(|method| method.starts_with("custom/"))
        .collect();

    assert!(
        custom_methods.is_empty(),
        "the client was asked: {custom_methods:?}"
    );
}

#[test]
fn should_exit_with_zero_after_shutdown() {
    let mut session = start_session_after_shutdown(env!("CARGO_BIN_EXE_greybel-lsp"));
    let status = session.exit();

    assert_eq!(status.code(), Some(0));
}

#[test]
fn should_answer_cancelled_requests_and_the_completion_queued_after_them() {
    let mut session = start_initialized_session(env!("CARGO_BIN_EXE_greybel-lsp"));

    session.send_requests_with_cancellations();

    let hover = session.receive_response(10);
    let references = session.receive_response(11);
    let completion = session.receive_response(12);
    let labels: Vec<&str> = completion["result"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["label"].as_str())
        .collect();

    assert_eq!(
        (&hover["error"]["code"], &references["error"]["code"]),
        (&json!(-32800), &json!(-32800))
    );
    assert!(labels.contains(&"greet"), "{labels:?}");
}
