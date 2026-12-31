use serde_json::{Value, json};

#[must_use]
pub fn initialize_params(root: &str, capabilities: &Value) -> Value {
    json!({
        "processId": null,
        "rootUri": null,
        "capabilities": capabilities,
        "workspaceFolders": [{ "uri": root, "name": "project" }]
    })
}

#[must_use]
pub fn create_did_open_params(uri: &str, language: &str, text: &str) -> Value {
    json!({ "textDocument": { "uri": uri, "languageId": language, "version": 1, "text": text } })
}
