use greybel_documents::Uri;
use greybel_lsp::types::{self as lsp, Notification as _, Request as _};
use greybel_lsp::{Message, Notification, PossibleReferences, Server};
use greybel_test_support::editor::lsp::create_did_open_params;
use serde_json::{Value, json};

use crate::support::{AnalysisLog, Client, SLOT_FILES, create_uri};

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
fn should_correct_imports_in_unopened_files_when_a_file_is_renamed() {
    let mut client = Client::start(&[
        (
            "main.src",
            "#import Bell from \"lib/bell.src\"\nprint Bell\n",
        ),
        ("other.src", "print 1\n"),
        ("lib/bell.src", "module.exports = 1\n"),
    ]);
    let edit = client
        .request_value(
            lsp::WillRenameFilesRequest::METHOD.as_str(),
            json!({ "files": [{
                "oldUri": create_uri("lib/bell.src"),
                "newUri": create_uri("sound/gong.src")
            }] }),
        )
        .expect("an edit");

    assert_eq!(
        edit["changes"],
        json!({ create_uri("main.src"): [{
            "range": {
                "start": { "line": 0, "character": 19 },
                "end": { "line": 0, "character": 31 }
            },
            "newText": "sound/gong.src"
        }] })
    );
}

#[test]
fn should_correct_import_paths_by_the_extensions_and_the_root_of_the_project() {
    let mut client = Client::start(&[
        (
            "main.src",
            "#import Bell from \"/lib/bell\"\n#import Tone from \"lib/tone\"\nprint Bell\n",
        ),
        ("lib/bell.gs", "module.exports = 1\n"),
        ("lib/tone.gs", "module.exports = 1\n"),
    ]);
    let edit = client
        .request_value(
            lsp::WillRenameFilesRequest::METHOD.as_str(),
            json!({ "files": [{
                "oldUri": create_uri("lib"),
                "newUri": create_uri("sound")
            }] }),
        )
        .expect("an edit");
    let texts: Vec<&str> = edit["changes"][create_uri("main.src")]
        .as_array()
        .expect("edits")
        .iter()
        .filter_map(|edit| edit["newText"].as_str())
        .collect();

    assert_eq!(texts, ["/sound/bell", "sound/tone"]);
}

#[test]
fn should_correct_import_paths_without_a_closing_quote() {
    for path in ["\"lib/bell.src", "\""] {
        let source = format!("#import Bell from {path}\nprint 1\n");
        let mut client = Client::start(&[
            ("main.src", source.as_str()),
            ("lib/bell.src", "module.exports = 1\n"),
        ]);
        let edit = client.request_value(
            lsp::WillRenameFilesRequest::METHOD.as_str(),
            json!({ "files": [{
                "oldUri": create_uri("lib/bell.src"),
                "newUri": create_uri("sound/gong.src")
            }] }),
        );

        assert!(edit.is_ok(), "{path}: {edit:?}");
    }
}

#[test]
fn should_correct_the_path_of_an_injected_file_with_any_extension() {
    let folder = std::env::temp_dir().join(format!("greybel-lsp-inject-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(folder.join("data")).expect("creates the folder");
    std::fs::write(folder.join("data/help.txt"), "help").expect("writes");
    std::fs::write(
        folder.join("main.src"),
        "text = #inject \"data/help.txt\";\nprint text\n",
    )
    .expect("writes");

    let mut client = Client::with_local_folder(&folder);
    let uri_of = |path: &str| format!("{}/{path}", client.root);
    let (main, old, new) = (
        uri_of("main.src"),
        uri_of("data/help.txt"),
        uri_of("data/guide.txt"),
    );
    let edit = client
        .request_value(
            lsp::WillRenameFilesRequest::METHOD.as_str(),
            json!({ "files": [{ "oldUri": old, "newUri": new }] }),
        )
        .expect("an edit");
    let _ = std::fs::remove_dir_all(&folder);

    assert_eq!(
        edit["changes"][main][0]["newText"],
        json!("data/guide.txt"),
        "{edit}"
    );
}

#[test]
fn should_offer_to_correct_imports_for_every_file() {
    let capabilities =
        serde_json::to_value(Client::new(&[]).initialize().capabilities).expect("serializes");

    assert_eq!(
        capabilities["workspace"]["fileOperations"]["willRename"],
        json!({ "filters": [{ "pattern": { "glob": "**/*" } }] })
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
            "textDocument": { "uri": create_uri("lib/util.src") },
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

const CONFIG_READER: &str = "print config\n";

fn create_closed_program_client(log: &AnalysisLog) -> Client {
    let mut client = Client::new(&[
        ("shared.src", CONFIG_READER),
        ("a.src", "config = 1\n#include \"shared.src\"\n"),
        ("b.src", "config = 2\n#include \"shared.src\"\n"),
    ]);

    client.server = Server::with_database(log.create_database());
    client.initialize();

    client
}

fn notify_file_change(client: &mut Client, path: &str, kind: u32) {
    client.notify_value(
        lsp::DidChangeWatchedFilesNotification::METHOD.as_str(),
        json!({ "changes": [{ "uri": create_uri(path), "type": kind }] }),
    );
}

fn diagnostic_messages(client: &Client, path: &str) -> Vec<String> {
    client.diagnostics[&create_uri(path)]
        .iter()
        .map(|diagnostic| match &diagnostic.message {
            lsp::Message::String(message) => message.clone(),
            lsp::Message::MarkupContent(content) => content.value.clone(),
        })
        .collect()
}

#[test]
fn should_answer_a_request_before_computing_diagnostics() {
    let log = AnalysisLog::default();
    let mut client = create_closed_program_client(&log);
    let uri = create_uri("shared.src");
    let (id, request) = client.create_request(
        lsp::DocumentSymbolRequest::METHOD.as_str(),
        json!({ "textDocument": { "uri": uri } }),
    );

    client.open("shared.src", CONFIG_READER);
    client.server.push(Message::Notification(Notification {
        method: lsp::DidChangeTextDocumentNotification::METHOD
            .as_str()
            .to_owned(),
        params: json!({
            "textDocument": { "uri": uri, "version": 2 },
            "contentChanges": [{ "text": format!("{CONFIG_READER}print missing\n") }]
        }),
    }));
    client.server.push(request);

    let mut batches = Vec::new();

    while client.server.has_queued_messages() {
        let output = client.server.process();

        if !output.is_empty() {
            batches.push(output);
        }
    }

    let is_response = |message: &Message| matches!(message, Message::Response(response) if response.id == Some(id.clone()));
    let is_diagnostics = |message: &Message| {
        matches!(message, Message::Notification(notification)
            if notification.is::<lsp::PublishDiagnosticsNotification>())
    };
    let position = |matches: &dyn Fn(&Message) -> bool| {
        batches.iter().position(|batch| batch.iter().any(matches))
    };

    assert!(position(&is_response).is_some());
    assert!(position(&is_response) < position(&is_diagnostics));
}

#[test]
fn should_analyze_unchanged_closed_programs_once() {
    let log = AnalysisLog::default();
    let mut client = create_closed_program_client(&log);

    client.open("shared.src", CONFIG_READER);

    let analysis_count = log.count();

    for _ in 0..3 {
        client.close("shared.src");
        client.open("shared.src", CONFIG_READER);
    }

    assert_eq!(analysis_count, 2, "one analysis per program");
    assert_eq!(log.count(), analysis_count, "reopening analyzes nothing");
    assert_eq!(
        diagnostic_messages(&client, "shared.src"),
        Vec::<String>::new()
    );
}

#[test]
fn should_analyze_only_the_closed_program_that_changed() {
    let log = AnalysisLog::default();
    let mut client = create_closed_program_client(&log);

    client.open("shared.src", CONFIG_READER);
    client.close("shared.src");
    client
        .files
        .insert(create_uri("b.src"), "#include \"shared.src\"\n".to_owned());
    notify_file_change(&mut client, "b.src", 2);

    let analysis_count_before = log.count();

    client.open("shared.src", CONFIG_READER);

    let messages = diagnostic_messages(&client, "shared.src");

    assert_eq!(log.count() - analysis_count_before, 1, "only b.src changed");
    assert!(
        messages.len() == 1
            && messages[0].contains("(when run from")
            && messages[0].contains("b.src"),
        "{messages:?}"
    );
}

#[test]
fn should_drop_the_diagnostics_of_a_deleted_closed_program() {
    let log = AnalysisLog::default();
    let mut client = create_closed_program_client(&log);

    client
        .files
        .insert(create_uri("b.src"), "#include \"shared.src\"\n".to_owned());
    notify_file_change(&mut client, "b.src", 2);
    client.open("shared.src", CONFIG_READER);

    let messages_before = diagnostic_messages(&client, "shared.src");

    client.close("shared.src");
    client.files.remove(&create_uri("b.src"));
    notify_file_change(&mut client, "b.src", 3);
    client.open("shared.src", CONFIG_READER);

    assert_eq!(messages_before.len(), 1, "{messages_before:?}");
    assert_eq!(
        diagnostic_messages(&client, "shared.src"),
        Vec::<String>::new()
    );
}

#[test]
fn should_analyze_only_programs_with_the_name_for_possible_references() {
    let log = AnalysisLog::default();
    let mut client = Client::new(&[
        ("shared.src", "Shared = {}\nShared.level = 1\n"),
        (
            "a.src",
            "#include \"shared.src\"\nread = function(row)\n  return row.level\nend function\n",
        ),
        ("b.src", "#include \"shared.src\"\nprint 1\n"),
        ("c.src", "#include \"shared.src\"\nprint 2\n"),
    ]);

    client.server = Server::with_database(log.create_database());
    client.initialize();

    let locations =
        client.request::<PossibleReferences>(Client::create_position_params("shared.src", 1, 8));

    assert_eq!(locations.len(), 1);
    assert_eq!(log.count(), 2, "shared.src and a.src");
}
