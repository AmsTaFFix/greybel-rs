use greybel_lsp::types::{self as lsp, ErrorCodes, LspErrorCodes, Request as _};
use greybel_lsp::{Message, RequestId, ResponseError};
use serde_json::{Value, json};

use crate::support::{
    AnalysisLog, Client, MAIN, create_cancellation, create_change, create_insertion,
    create_project, create_project_with_common_file, create_uri,
};

fn create_open_project() -> Client {
    let mut client = create_project();

    client.open("main.src", MAIN);

    client
}

fn create_inlay_hint_request(client: &mut Client, path: &str) -> (RequestId, Message) {
    client.create_request(
        lsp::InlayHintRequest::METHOD.as_str(),
        json!({
            "textDocument": { "uri": create_uri(path) },
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 9, "character": 0 } }
        }),
    )
}

fn create_completion_request(client: &mut Client, line: u32) -> (RequestId, Message) {
    client.create_request(
        lsp::CompletionRequest::METHOD.as_str(),
        Client::create_position_params("main.src", line, 0),
    )
}

fn collect_labels(result: Value) -> Vec<String> {
    let items: Vec<lsp::CompletionItem> = serde_json::from_value(result).expect("items");

    items.into_iter().map(|item| item.label).collect()
}

fn is_cancellation_error(error: &ResponseError) -> bool {
    error.code == ErrorCodes::Custom(LspErrorCodes::RequestCancelled.into())
}

#[test]
fn should_answer_a_queued_request_the_client_cancelled_with_request_cancelled() {
    let mut client = create_open_project();
    let (hints, hint_request) = create_inlay_hint_request(&mut client, "main.src");
    let (completion, completion_request) = create_completion_request(&mut client, 3);

    client.send_batch(vec![
        hint_request,
        create_cancellation(&hints),
        completion_request,
    ]);

    let error = client.take_response(&hints).expect_err("cancelled");
    let labels = collect_labels(client.take_response(&completion).expect("completes"));

    assert!(is_cancellation_error(&error), "{error:?}");
    assert!(labels.contains(&"message".to_owned()), "{labels:?}");
}

#[test]
fn should_apply_edits_queued_around_cancelled_requests() {
    let mut client = create_open_project();
    let diagnostic_count = client.diagnostic_versions.len();
    let (hints, hint_request) = create_inlay_hint_request(&mut client, "main.src");
    let (completion, completion_request) = create_completion_request(&mut client, 5);

    client.send_batch(vec![
        create_change("main.src", 2, &create_insertion(3, 0, "first = absent\n")),
        hint_request,
        create_cancellation(&hints),
        create_change("main.src", 3, &create_insertion(4, 0, "second = missing\n")),
        completion_request,
    ]);

    let error = client.take_response(&hints).expect_err("cancelled");
    let labels = collect_labels(client.take_response(&completion).expect("completes"));

    assert!(is_cancellation_error(&error), "{error:?}");
    assert!(
        labels.contains(&"first".to_owned()) && labels.contains(&"second".to_owned()),
        "{labels:?}"
    );
    assert_eq!(
        client.diagnostic_versions[diagnostic_count..],
        [Some(3)],
        "diagnostics skip the version typed past"
    );
}

#[test]
fn should_answer_a_completion_queued_after_cancelled_requests_without_their_analyses() {
    let log = AnalysisLog::default();
    let mut client = create_project_with_common_file(&log);
    let (first, first_request) = create_inlay_hint_request(&mut client, "a.src");
    let (second, second_request) = create_inlay_hint_request(&mut client, "b.src");
    let (completion, completion_request) = client.create_request(
        lsp::CompletionRequest::METHOD.as_str(),
        Client::create_position_params("small.src", 1, 0),
    );
    let count_before = log.count();

    client.send_batch(vec![
        first_request,
        second_request,
        create_cancellation(&first),
        create_cancellation(&second),
        completion_request,
    ]);

    let count_after_queue = log.count();
    let labels = collect_labels(client.take_response(&completion).expect("completes"));
    let (hints, hint_request) = create_inlay_hint_request(&mut client, "a.src");

    client.send_batch(vec![hint_request]);
    client.take_response(&hints).expect("answers");

    assert!(is_cancellation_error(
        &client.take_response(&first).expect_err("cancelled")
    ));
    assert!(is_cancellation_error(
        &client.take_response(&second).expect_err("cancelled")
    ));
    assert!(labels.contains(&"small".to_owned()), "{labels:?}");
    assert_eq!(
        (
            count_after_queue - count_before,
            log.count() - count_after_queue
        ),
        (1, 1),
        "the queue analyzes small.src only; a request for a.src analyzes it"
    );
}

#[test]
fn should_stop_a_request_the_client_cancels_while_it_runs() {
    let log = AnalysisLog::default();
    let mut client = create_project_with_common_file(&log);
    let (hints, hint_request) = create_inlay_hint_request(&mut client, "shared.src");
    let cancellation = create_cancellation(&hints);
    let count_before = log.count();

    log.interrupt(client.server.input_monitor(), cancellation.clone());
    client.send_batch(vec![hint_request]);

    let count_after_request = log.count();

    client.send_batch(vec![cancellation]);

    let error = client.take_response(&hints).expect_err("cancelled");

    assert!(is_cancellation_error(&error), "{error:?}");
    assert_eq!(
        count_after_request - count_before,
        1,
        "the request stops after the first of its two programs"
    );
}

#[test]
fn should_answer_a_request_that_completed_before_its_cancellation() {
    let mut client = create_open_project();
    let (completion, completion_request) = create_completion_request(&mut client, 3);

    client.send_batch(vec![completion_request]);
    client.send_batch(vec![create_cancellation(&completion)]);

    let labels = collect_labels(client.take_response(&completion).expect("completes"));
    let (next, next_request) = create_completion_request(&mut client, 3);

    client.send_batch(vec![next_request]);

    assert!(labels.contains(&"message".to_owned()), "{labels:?}");
    assert!(client.take_response(&next).is_ok());
}
