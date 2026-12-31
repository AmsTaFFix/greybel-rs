use greybel_documents::Uri;
use greybel_lsp::types::{self as lsp, Notification as _, Request as _};
use greybel_test_support::editor::lsp::create_did_open_params;
use serde_json::{Value, json};

use crate::support::{Client, SLOT_FILES};

const FILES: [(&str, &str); 7] = [
    (
        "app.src",
        "config = 2\n#include \"lib/util.src\"\nresult = helper(1)\nprint result\n",
    ),
    (
        "other.src",
        "config = 3\n#include \"lib/util.src\"\nprint helper(2)\n",
    ),
    (
        "lib/util.src",
        "#include \"base.src\"\nhelper = function(value)\n  return value + base + config\nend function\n",
    ),
    ("lib/base.src", "base = 1\n"),
    (
        "tools/names.src",
        "alpha = 1\nbeta = function\n  return alpha\nend function\n",
    ),
    ("uses.src", "print alpha\n"),
    ("paths.src", "#include \"lib/\"\n"),
];

enum FileAccess {
    Client,
    Local,
}

struct Fixture {
    client: Client,
    folder: Option<std::path::PathBuf>,
}

impl Fixture {
    fn start(access: &FileAccess, name: &str) -> Self {
        let files: Vec<(&str, &str)> = FILES.iter().chain(&SLOT_FILES).copied().collect();

        match access {
            FileAccess::Client => Self {
                client: Client::start(&files),
                folder: None,
            },
            FileAccess::Local => {
                let folder = std::env::temp_dir().join(format!(
                    "greybel-lsp-residency-{name}-{}",
                    std::process::id()
                ));
                let _ = std::fs::remove_dir_all(&folder);

                for (path, text) in &files {
                    let file = folder.join(path);

                    std::fs::create_dir_all(file.parent().expect("a folder"))
                        .expect("creates the folder");
                    std::fs::write(file, text).expect("writes the file");
                }

                Self {
                    client: Client::with_local_folder(&folder),
                    folder: Some(folder),
                }
            }
        }
    }

    fn uri(&self, path: &str) -> String {
        format!("{}/{path}", self.client.root)
    }

    fn open(&mut self, path: &str) {
        let text = FILES
            .iter()
            .chain(&SLOT_FILES)
            .find(|(file, _)| *file == path)
            .map(|(_, text)| *text)
            .expect("a fixture file");
        let params = create_did_open_params(&self.uri(path), "greyscript", text);

        self.client.notify_value(
            lsp::DidOpenTextDocumentNotification::METHOD.as_str(),
            params,
        );
    }

    fn open_every_file(&mut self) {
        for (path, _) in FILES.iter().chain(&SLOT_FILES) {
            self.open(path);
        }
    }

    fn request(&mut self, method: &str, path: &str, extra: &Value) -> Value {
        let mut params = json!({ "textDocument": { "uri": self.uri(path) } });

        for (key, value) in extra.as_object().expect("an object") {
            params[key] = value.clone();
        }

        self.client
            .request_value(method, params)
            .unwrap_or_else(|error| panic!("{method} failed: {error:?}"))
    }

    fn normalize_response(&self, value: &Value) -> String {
        let text = value.to_string().replace(&self.client.root, "");

        match &self.folder {
            Some(folder) => {
                // The root's path as the JSON of a response writes it: escaped, and on Windows with a lowercase drive.
                let label = Uri::parse(&self.client.root).expect("the root URI").label();
                let label = serde_json::to_string(&label).expect("a JSON string");

                text.replace(label.trim_matches('"'), "")
                    .replace(&folder.to_string_lossy().into_owned(), "")
            }
            None => text,
        }
    }

    fn diagnostics(&self, path: &str) -> Vec<lsp::Diagnostic> {
        self.client
            .diagnostics
            .get(&self.uri(path))
            .cloned()
            .unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

fn position(line: u32, character: u32) -> Value {
    json!({ "position": { "line": line, "character": character } })
}

fn assert_same_response(open_path: &str, method: &str, path: &str, extra: &Value) {
    for (access, name) in [(FileAccess::Client, "client"), (FileAccess::Local, "local")] {
        let mut fixture = Fixture::start(&access, &format!("{name}-{}", method.replace('/', "-")));

        fixture.open(open_path);

        let response = fixture.request(method, path, extra);
        let mut reference = Fixture::start(&access, &format!("{name}-reference"));

        reference.open_every_file();

        let reference_response = reference.request(method, path, extra);

        assert!(
            !reference_response.is_null() && reference_response != json!([]),
            "{method} has a result with every file open"
        );
        assert_eq!(
            fixture.normalize_response(&response),
            reference.normalize_response(&reference_response),
            "{method} in {path} ({name} files)"
        );
    }
}

#[test]
fn should_find_references_in_unopened_importers() {
    assert_same_response(
        "lib/util.src",
        lsp::ReferencesRequest::METHOD.as_str(),
        "lib/util.src",
        &json!({ "position": { "line": 1, "character": 1 }, "context": { "includeDeclaration": true } }),
    );
}

#[test]
fn should_find_references_through_unopened_includes() {
    assert_same_response(
        "app.src",
        lsp::ReferencesRequest::METHOD.as_str(),
        "app.src",
        &json!({ "position": { "line": 2, "character": 10 }, "context": { "includeDeclaration": true } }),
    );
}

#[test]
fn should_find_member_references_across_unopened_modules() {
    assert_same_response(
        "save_slots.src",
        lsp::ReferencesRequest::METHOD.as_str(),
        "save_slots.src",
        &json!({ "position": { "line": 6, "character": 12 }, "context": { "includeDeclaration": true } }),
    );
}

#[test]
fn should_rename_in_unopened_files() {
    assert_same_response(
        "other.src",
        lsp::RenameRequest::METHOD.as_str(),
        "other.src",
        &json!({ "position": { "line": 2, "character": 7 }, "newName": "assist" }),
    );
}

#[test]
fn should_go_to_a_definition_in_an_unopened_include() {
    assert_same_response(
        "lib/util.src",
        lsp::DefinitionRequest::METHOD.as_str(),
        "lib/util.src",
        &position(2, 18),
    );
}

#[test]
fn should_go_to_a_type_definition_in_an_unopened_module() {
    assert_same_response(
        "main.src",
        lsp::TypeDefinitionRequest::METHOD.as_str(),
        "main.src",
        &position(3, 34),
    );
}

#[test]
fn should_suggest_an_include_of_an_unopened_file() {
    assert_same_response(
        "uses.src",
        lsp::CodeActionRequest::METHOD.as_str(),
        "uses.src",
        &json!({
            "range": { "start": { "line": 0, "character": 6 }, "end": { "line": 0, "character": 11 } },
            "context": { "diagnostics": [] }
        }),
    );
}

#[test]
fn should_complete_import_paths_of_unopened_files() {
    assert_same_response(
        "paths.src",
        lsp::CompletionRequest::METHOD.as_str(),
        "paths.src",
        &position(0, 14),
    );
}

#[test]
fn should_list_workspace_symbols_of_unopened_files() {
    for (access, name) in [(FileAccess::Client, "client"), (FileAccess::Local, "local")] {
        let mut fixture = Fixture::start(&access, &format!("symbols-{name}"));
        let symbols = fixture
            .client
            .request_value(
                lsp::WorkspaceSymbolRequest::METHOD.as_str(),
                json!({ "query": "" }),
            )
            .expect("symbols");

        fixture.open_every_file();

        let reference_symbols = fixture
            .client
            .request_value(
                lsp::WorkspaceSymbolRequest::METHOD.as_str(),
                json!({ "query": "" }),
            )
            .expect("symbols");

        assert!(
            reference_symbols
                .as_array()
                .is_some_and(|symbols| symbols.len() > 5),
            "{reference_symbols}"
        );
        assert_eq!(symbols, reference_symbols, "{name} files");
    }
}

#[test]
fn should_check_a_file_in_the_programs_of_its_unopened_importers() {
    for (access, name) in [(FileAccess::Client, "client"), (FileAccess::Local, "local")] {
        let mut fixture = Fixture::start(&access, &format!("diagnostics-{name}"));

        fixture.open("lib/util.src");

        let diagnostics = fixture.diagnostics("lib/util.src");
        let mut reference = Fixture::start(&access, &format!("diagnostics-{name}-reference"));

        reference.open_every_file();

        assert_eq!(
            diagnostics,
            reference.diagnostics("lib/util.src"),
            "{name} files"
        );
        assert!(
            diagnostics.iter().all(|diagnostic| diagnostic.code
                != Some(lsp::Code::String("unresolved-reference".to_owned()))),
            "`config` comes from the importers: {diagnostics:?}"
        );
    }
}

#[test]
fn should_defer_a_reference_request_until_its_files_load() {
    let mut client = Client::new(&FILES);

    client.initialize();
    client.automatic_read_responses = false;
    client.open("lib/util.src", FILES[2].1);
    client.release_reads();

    let (id, request) = client.create_request(
        lsp::ReferencesRequest::METHOD.as_str(),
        json!({
            "textDocument": { "uri": crate::support::create_uri("lib/util.src") },
            "position": { "line": 1, "character": 1 },
            "context": { "includeDeclaration": true }
        }),
    );

    client.send(request);
    assert!(
        !client.pending_requests.is_empty(),
        "the importers are read before the request runs"
    );

    client.automatic_read_responses = true;
    client.release_reads();

    let locations = client.take_response(&id).expect("references");
    let uris: Vec<&str> = locations
        .as_array()
        .expect("locations")
        .iter()
        .filter_map(|location| location["uri"].as_str())
        .collect();

    assert!(
        uris.iter().any(|uri| uri.ends_with("/other.src")),
        "{uris:?}"
    );
}
