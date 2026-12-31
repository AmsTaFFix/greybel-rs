use greybel_lsp::types::{self as lsp};
use serde_json::json;

use crate::support::{Client, create_client_with_disabled_features, create_uri};

#[test]
fn should_switch_diagnostics_off_by_a_setting() {
    let mut client = create_client_with_disabled_features();

    client.open("main.src", "print missing\n");
    assert!(client.collect_codes("main.src").is_empty());
}

#[test]
fn should_switch_hover_off_by_a_setting() {
    let mut client = create_client_with_disabled_features();

    client.open("main.src", "print missing\n");

    let hover =
        client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 0, 7));

    assert!(hover.is_none());
}

#[test]
fn should_take_the_file_extensions_from_the_settings() {
    let client = create_client_with_disabled_features();

    let extensions = &client.server.settings().source.extensions;

    assert_eq!(*extensions, ["src"]);
}

#[test]
fn should_switch_diagnostics_on_by_a_configuration_change() {
    let mut client = create_client_with_disabled_features();

    client.open("main.src", "print missing\n");
    client.request::<lsp::HoverRequest>(Client::create_position_params("main.src", 0, 7));
    client.notify_value(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "greybel": { "features": { "diagnostics": true } } } }),
    );
    assert_eq!(client.collect_codes("main.src"), ["unresolved-reference"]);
}

#[test]
fn should_set_each_diagnostics_level_by_its_code() {
    let mut client = Client::with_settings(
        &[],
        json!({
            "source": {
                "diagnostics": { "unresolved-reference": "off", "native-override": "error" }
            }
        }),
    );

    client.open("main.src", "print missing\nprint = 1\n");

    let severities: Vec<Option<lsp::DiagnosticSeverity>> = client.diagnostics
        [&create_uri("main.src")]
        .iter()
        .map(|diagnostic| diagnostic.severity)
        .collect();

    assert_eq!(client.collect_codes("main.src"), ["native-override"]);
    assert_eq!(severities, [Some(lsp::DiagnosticSeverity::Error)]);
}

#[test]
fn should_report_settings_it_cannot_read_and_keep_the_settings_it_has() {
    let mut client = create_client_with_disabled_features();

    client.notify_value(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "greybel": { "source": { "extensions": "src" } } } }),
    );

    assert_eq!(
        client.messages,
        [
            "greybel-lsp ignores the `greybel` settings: `source.extensions` at line 1, column 25: expected an array, not a string"
        ]
    );
    assert_eq!(client.server.settings().source.extensions, ["src"]);
}

#[test]
fn should_skip_a_diagnostic_code_it_does_not_know() {
    let client = Client::with_settings(
        &[],
        json!({ "source": { "diagnostics": { "a-newer-code": "off", "shadowing": "error" } } }),
    );

    assert!(client.messages.is_empty(), "{:?}", client.messages);
    assert_eq!(client.server.settings().source.diagnostics.len(), 1);
}

#[test]
fn should_read_unset_settings_as_the_defaults() {
    let mut client = Client::with_settings(&[], json!([]));

    client.notify_value(
        "workspace/didChangeConfiguration",
        json!({ "settings": { "greybel": null } }),
    );

    assert!(client.messages.is_empty(), "{:?}", client.messages);
    assert!(client.server.settings().features.hover_documentation);
}
