use greybel_documents::Uri;
use greybel_lsp::types::{self as lsp, Notification as _, Request as _};
use greybel_lsp::{MemberMove, Message, Notification, Server};
use greybel_test_support::editor::lsp::create_did_open_params;
use greybel_type_analyzer::Database;
use serde_json::{Value, json};

use crate::support::{
    AnalysisLog, Client, SLOT_FILES, create_cancellation, create_label, create_uri,
};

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

const BELL_FILES: [(&str, &str); 4] = [
    (
        "lib/bell.src",
        "Bell = {}\n\nBell.ring = function()\n    return 1\nend function\n\nmodule.exports = Bell\n",
    ),
    ("lib/gong.src", "Gong = {}\n\nmodule.exports = Gong\n"),
    (
        "main.src",
        "#import Bell from \"lib/bell.src\"\nprint Bell.ring\n",
    ),
    ("horn.src", "Horn = {}\n\nmodule.exports = Horn\n"),
];

fn move_ring(client: &mut Client, target: &str) -> Result<Value, greybel_lsp::ResponseError> {
    client.request_value(
        MemberMove::METHOD.as_str(),
        json!({
            "textDocument": { "uri": create_uri("lib/bell.src") },
            "position": { "line": 2, "character": 5 },
            "targetUri": create_uri(target)
        }),
    )
}

#[test]
fn should_refuse_a_move_in_a_circle_without_analyzing_programs() {
    let log = AnalysisLog::default();
    let mut client = Client::new(&[
        (
            "lib/bell.src",
            "#import Gong from \"gong.src\"\nBell = {}\nBell.ring = 1\nBell.both = Bell.ring + Gong.size\nmodule.exports = Bell\n",
        ),
        (
            "lib/gong.src",
            "#import Ore from \"ore.src\"\nGong = {}\nGong.size = Ore.size\nmodule.exports = Gong\n",
        ),
        (
            "lib/ore.src",
            "Ore = {}\nOre.size = 2\nmodule.exports = Ore\n",
        ),
        (
            "main.src",
            "#import Ore from \"lib/ore.src\"\n#import Gong from \"lib/gong.src\"\nprint Ore.size + Gong.size\n",
        ),
        (
            "other.src",
            "#import Ore from \"lib/ore.src\"\nprint Ore.size\n",
        ),
    ]);

    client.server = Server::with_database(log.create_database());
    client.initialize();

    let refusal = client
        .request_value(
            MemberMove::METHOD.as_str(),
            json!({
                "textDocument": { "uri": create_uri("lib/ore.src") },
                "position": { "line": 1, "character": 5 },
                "targetUri": create_uri("lib/bell.src")
            }),
        )
        .expect_err("a refusal");

    assert!(refusal.message.contains("import each other in a circle"));
    assert_eq!(log.count(), 2, "the two modules alone");
}

#[test]
fn should_move_a_member_between_unopened_files() {
    let create_edit = |start: (u32, u32), end: (u32, u32), text: &str| {
        json!({
            "range": {
                "start": { "line": start.0, "character": start.1 },
                "end": { "line": end.0, "character": end.1 }
            },
            "newText": text
        })
    };
    let mut client = Client::start(&BELL_FILES);
    let edit = move_ring(&mut client, "lib/gong.src").expect("an edit");

    assert_eq!(
        edit["changes"],
        json!({
            create_uri("lib/bell.src"): [create_edit((2, 0), (6, 0), "")],
            create_uri("lib/gong.src"): [create_edit(
                (2, 0),
                (2, 0),
                "Gong.ring = function()\n    return 1\nend function\n\n"
            )],
            create_uri("main.src"): [
                create_edit((0, 0), (1, 0), "#import Gong from \"lib/gong.src\"\n"),
                create_edit((1, 6), (1, 10), "Gong")
            ]
        })
    );
}

#[test]
fn should_say_why_a_member_can_not_be_moved() {
    let mut client = Client::start(&BELL_FILES);
    let refusal = move_ring(&mut client, "main.src").expect_err("a refusal");

    assert_eq!(
        refusal.message,
        format!(
            "Can't move: {}:2: the last statement of the file is not `module.exports = Name`.",
            create_label("main.src")
        )
    );
}

#[test]
fn should_find_incoming_callers_in_unopened_importers() {
    for (access, name) in [(FileAccess::Client, "client"), (FileAccess::Local, "local")] {
        let mut fixture = Fixture::start(&access, &format!("{name}-incoming-calls"));

        fixture.open("lib/util.src");

        let prepared = fixture.request(
            lsp::CallHierarchyPrepareRequest::METHOD.as_str(),
            "lib/util.src",
            &position(1, 1),
        );
        let item = prepared
            .as_array()
            .and_then(|items| items.first())
            .cloned()
            .unwrap_or_else(|| panic!("a call hierarchy item ({name} files)"));

        let calls = fixture
            .client
            .request_value(
                lsp::CallHierarchyIncomingCallsRequest::METHOD.as_str(),
                json!({ "item": item }),
            )
            .unwrap_or_else(|error| panic!("incoming calls failed: {error:?} ({name} files)"));

        let names: Vec<String> = calls
            .as_array()
            .unwrap_or_else(|| panic!("an array ({name} files)"))
            .iter()
            .filter_map(|call| call["from"]["name"].as_str().map(str::to_owned))
            .collect();

        assert!(
            names.iter().any(|caller| caller.ends_with("app.src")),
            "{names:?} ({name} files)"
        );
    }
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
fn should_see_changes_on_disk_that_nobody_reports() {
    let mut fixture = Fixture::start(&FileAccess::Local, "unreported");
    let folder = fixture.folder.clone().expect("a local folder");

    for index in 0..8 {
        std::fs::write(folder.join(format!("single{index}.src")), "print 1\n")
            .expect("writes the file");
    }

    let find_references = |fixture: &mut Fixture| {
        // Requests in enough other programs release the files of the last search.
        for index in 0..8 {
            fixture.request(
                lsp::HoverRequest::METHOD.as_str(),
                &format!("single{index}.src"),
                &position(0, 1),
            );
        }

        let locations = fixture.request(
            lsp::ReferencesRequest::METHOD.as_str(),
            "lib/util.src",
            &json!({ "position": { "line": 1, "character": 1 }, "context": { "includeDeclaration": true } }),
        );

        locations
            .as_array()
            .expect("locations")
            .iter()
            .map(|location| {
                let uri = location["uri"].as_str().expect("a URI");

                format!(
                    "{}:{}",
                    uri.rsplit('/').next().unwrap_or_default(),
                    location["range"]["start"]["line"]
                )
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(
        find_references(&mut fixture),
        ["app.src:2", "util.src:1", "other.src:2"]
    );

    std::fs::write(
        folder.join("app.src"),
        "config = 2\n#include \"lib/util.src\"\n\n\nprint helper(1)\n",
    )
    .expect("writes the file");

    assert_eq!(
        find_references(&mut fixture),
        ["app.src:4", "util.src:1", "other.src:2"]
    );

    std::fs::remove_file(folder.join("other.src")).expect("removes the file");

    assert_eq!(find_references(&mut fixture), ["app.src:4", "util.src:1"]);
}

#[test]
fn should_check_a_file_in_more_programs_than_stay_analyzed() {
    let count = Database::ANALYSIS_LIMIT + 8;
    let programs: Vec<(String, String)> = (0..count)
        .map(|index| {
            let definition = if index == 5 { "" } else { "config = 1\n" };

            (
                format!("program{index}.src"),
                format!("{definition}#include \"shared.src\"\n"),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = vec![("shared.src", CONFIG_READER)];

    files.extend(
        programs
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );

    let mut client = Client::start(&files);

    client.open("shared.src", CONFIG_READER);

    let messages = diagnostic_messages(&client, "shared.src");

    assert!(
        messages.len() == 1 && messages[0].contains("program5.src"),
        "{messages:?}"
    );
}

const TYPO: &str = "print confg\nread = function\n  unused = 1\nend function\n";

fn create_client_with_many_programs(log: &AnalysisLog, settings: Value) -> Client {
    let programs: Vec<(String, String)> = (0..20)
        .map(|index| {
            (
                format!("program{index:02}.src"),
                format!("config = {index}\n#include \"shared.src\"\n"),
            )
        })
        .collect();
    let files: Vec<(&str, &str)> = programs
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .chain([("shared.src", TYPO)])
        .collect();
    let mut client = Client::with_settings(&files, settings);

    client.server = Server::with_database(log.create_database());
    client.initialize();

    client
}

fn create_code_action_request(client: &mut Client) -> (greybel_lsp::RequestId, Message) {
    client.create_request(
        lsp::CodeActionRequest::METHOD.as_str(),
        json!({
            "textDocument": { "uri": create_uri("shared.src") },
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 9, "character": 0 } },
            "context": { "diagnostics": [] }
        }),
    )
}

fn code_action_titles(client: &mut Client) -> Vec<String> {
    let (id, request) = create_code_action_request(client);

    client.send_batch(vec![request]);

    client
        .take_response(&id)
        .expect("actions")
        .as_array()
        .expect("an array")
        .iter()
        .filter_map(|action| action["title"].as_str().map(str::to_owned))
        .collect()
}

const TYPO_FIXES: [&str; 7] = [
    "Change to \"config\"",
    "Remove the assignment to \"unused\"",
    "Rename to \"_unused\"",
    "Ignore \"unresolved-reference\" on this line",
    "Ignore \"unresolved-reference\" in this file",
    "Ignore \"unused-local\" on this line",
    "Ignore \"unused-local\" in this file",
];

#[test]
fn should_offer_fixes_from_a_few_programs_of_an_unopened_file() {
    let log = AnalysisLog::default();
    let mut client = create_client_with_many_programs(&log, json!({}));
    let count_before = log.count();

    assert_eq!(code_action_titles(&mut client), TYPO_FIXES);
    assert_eq!(
        log.count() - count_before,
        9,
        "the file and 8 of its 20 programs"
    );
}

#[test]
fn should_hover_and_complete_from_a_few_programs_despite_an_unresolved_variable() {
    for method in [lsp::HoverRequest::METHOD, lsp::CompletionRequest::METHOD] {
        let log = AnalysisLog::default();
        let mut client = create_client_with_many_programs(&log, json!({}));
        let count_before = log.count();
        let result = client
            .request_value(
                method.as_str(),
                Client::create_position_params("shared.src", 1, 1),
            )
            .expect("a result");

        assert!(!result.is_null());
        assert_eq!(
            log.count() - count_before,
            9,
            "the file and 8 of its 20 programs"
        );
    }
}

#[test]
fn should_offer_fixes_for_the_published_diagnostics_without_their_analyses() {
    let log = AnalysisLog::default();
    let mut client = create_client_with_many_programs(&log, json!({}));

    client.open("shared.src", TYPO);

    let count_before = log.count();

    assert_eq!(code_action_titles(&mut client), TYPO_FIXES);
    assert!(
        log.count() - count_before <= 9,
        "{} analyses after the diagnostics",
        log.count() - count_before
    );
}

#[test]
fn should_offer_no_fix_for_a_diagnostic_the_settings_turn_off() {
    let log = AnalysisLog::default();
    let mut client = create_client_with_many_programs(
        &log,
        json!({ "source": { "diagnostics": { "unresolved-reference": "off", "unused-local": "off" } } }),
    );
    let titles = code_action_titles(&mut client);

    assert_eq!(titles, Vec::<String>::new());
}

#[test]
fn should_stop_a_code_action_request_that_the_client_cancels() {
    let log = AnalysisLog::default();
    let mut client = create_client_with_many_programs(&log, json!({}));
    let (id, request) = create_code_action_request(&mut client);
    let cancellation = create_cancellation(&id);
    let count_before = log.count();

    log.interrupt(client.server.input_monitor(), cancellation.clone());
    client.send_batch(vec![request]);
    client.send_batch(vec![cancellation]);

    assert!(client.take_response(&id).is_err());
    assert_eq!(
        log.count() - count_before,
        1,
        "the request stops after the analysis of the file alone"
    );
}
