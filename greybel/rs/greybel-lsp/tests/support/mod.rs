#![allow(dead_code)]

pub mod highlight;
pub mod ts;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use greybel_documents::{FilePattern, Uri};
use greybel_lsp::types::{self as lsp, Notification as _, Request as _};
use greybel_lsp::{
    FileRead, FileSearch, FindFolderFilesRequest, FolderSearch, InputMonitor, Message,
    Notification, Request, RequestId, Response, ResponseError, Server,
};
use greybel_test_support::editor::lsp::{create_did_open_params, initialize_params};
use greybel_type_analyzer::Database;
use salsa::EventKind;
use serde_json::{Value, json};

pub const ROOT: &str = "file:///My%20Project%23%C3%A9";

pub fn create_uri(path: &str) -> String {
    format!("{ROOT}/{path}")
}

pub fn create_label(path: &str) -> String {
    Uri::parse(&create_uri(path)).expect("a file URI").label()
}

pub struct Client {
    pub server: Server,
    pub root: String,
    pub files: BTreeMap<String, String>,
    pub settings: Value,
    pub options: Value,
    pub definition_links: bool,
    pub watcher_registration: bool,
    pub change_annotations: bool,
    pub possible_references: bool,
    pub version_support: bool,
    pub registrations: Vec<(String, Value)>,
    pub file_searches: Vec<String>,
    pub file_search_exclusions: Vec<Option<String>>,
    /// Every file search is answered with all files.
    pub ignores_search_patterns: bool,
    pub folder_searches: Vec<Vec<String>>,
    pub folder_search_globs: Vec<String>,
    pub has_folder_search: bool,
    pub automatic_folder_search_responses: bool,
    pub folder_search_requests: Vec<Request>,
    pub automatic_read_responses: bool,
    pub pending_requests: Vec<Request>,
    pub requests: Vec<String>,
    pub diagnostics: HashMap<String, Vec<lsp::Diagnostic>>,
    pub published_uris: Vec<String>,
    pub diagnostic_versions: Vec<Option<i32>>,
    pub messages: Vec<String>,
    responses: HashMap<RequestId, Response>,
    next_id: i64,
}

impl Client {
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self {
            server: Server::new(),
            root: ROOT.to_owned(),
            files: files
                .iter()
                .map(|(path, text)| (create_uri(path), (*text).to_owned()))
                .collect(),
            settings: json!({}),
            options: json!({}),
            messages: Vec::new(),
            definition_links: false,
            watcher_registration: false,
            change_annotations: false,
            possible_references: false,
            version_support: false,
            registrations: Vec::new(),
            file_searches: Vec::new(),
            file_search_exclusions: Vec::new(),
            ignores_search_patterns: false,
            folder_searches: Vec::new(),
            folder_search_globs: Vec::new(),
            has_folder_search: true,
            automatic_folder_search_responses: true,
            folder_search_requests: Vec::new(),
            automatic_read_responses: true,
            pending_requests: Vec::new(),
            requests: Vec::new(),
            diagnostics: HashMap::new(),
            published_uris: Vec::new(),
            diagnostic_versions: Vec::new(),
            responses: HashMap::new(),
            next_id: 0,
        }
    }

    pub fn with_local_folder(folder: &std::path::Path) -> Self {
        let mut client = Self::new(&[]);

        client.server = Server::with_local_files();
        client.root = Uri::file(&folder.to_string_lossy()).to_string();
        client.initialize();

        client
    }

    pub fn start(files: &[(&str, &str)]) -> Self {
        let mut client = Self::new(files);

        client.initialize();

        client
    }

    pub fn with_settings(files: &[(&str, &str)], settings: Value) -> Self {
        let mut client = Self::new(files);

        client.settings = settings;
        client.initialize();

        client
    }

    pub fn with_dialect(files: &[(&str, &str)], dialect: &str) -> Self {
        let mut client = Self::new(files);

        client.options = json!({ "dialect": dialect });
        client.initialize();

        client
    }

    pub fn initialize(&mut self) -> lsp::InitializeResult {
        let result = self.try_initialize().expect("initializes");

        serde_json::from_value(result).expect("an initialize result")
    }

    pub fn try_initialize(&mut self) -> Result<Value, greybel_lsp::ResponseError> {
        let result = self.request_initialize()?;

        self.send(create_initialized());

        Ok(result)
    }

    /// Without the notification that lets the server look for files.
    pub fn request_initialize(&mut self) -> Result<Value, greybel_lsp::ResponseError> {
        let mut params = initialize_params(
            &self.root,
            &json!({
                "experimental": { "possibleReferences": self.possible_references },
                "workspace": {
                    "configuration": true,
                    "didChangeWatchedFiles": { "dynamicRegistration": self.watcher_registration },
                    "workspaceEdit": if self.change_annotations {
                        json!({ "documentChanges": true, "changeAnnotationSupport": { "groupsOnLabel": true } })
                    } else {
                        json!({})
                    }
                },
                "textDocument": {
                    "hover": { "contentFormat": ["markdown", "plaintext"] },
                    "definition": { "linkSupport": self.definition_links },
                    "publishDiagnostics": { "versionSupport": self.version_support }
                }
            }),
        );

        params["initializationOptions"] = self.options.clone();

        self.request_value(lsp::InitializeRequest::METHOD.as_str(), params)
    }

    pub fn send(&mut self, message: Message) {
        let mut queue = VecDeque::from([message]);

        while let Some(message) = queue.pop_front() {
            let replies = self.server.receive(message);

            for message in replies {
                if let Some(reply) = self.handle(message) {
                    queue.push_back(reply);
                }
            }
        }
    }

    /// Queues every message before processing begins.
    pub fn send_batch(&mut self, messages: Vec<Message>) {
        for message in messages {
            self.server.push(message);
        }

        while self.server.has_queued_messages() {
            for message in self.server.process() {
                if let Some(reply) = self.handle(message) {
                    self.server.push(reply);
                }
            }
        }
    }

    pub fn create_request(&mut self, method: &str, params: Value) -> (RequestId, Message) {
        let id = RequestId::Number(self.next_id);

        self.next_id += 1;

        (
            id.clone(),
            Message::Request(Request {
                id,
                method: method.to_owned(),
                params,
            }),
        )
    }

    pub fn take_response(&mut self, id: &RequestId) -> Result<Value, greybel_lsp::ResponseError> {
        self.responses.remove(id).expect("a response").outcome
    }

    pub fn release_reads(&mut self) {
        let reads = std::mem::take(&mut self.pending_requests);

        for request in reads {
            let reply = self.read(&request);

            self.send(reply);
        }
    }

    pub fn release_folder_search(&mut self) -> bool {
        if self.folder_search_requests.is_empty() {
            return false;
        }

        let request = self.folder_search_requests.remove(0);
        let reply = self.search_folders(&request);

        self.send(reply);

        true
    }

    fn search_folders(&mut self, request: &Request) -> Message {
        let params = request
            .params::<FolderSearch>()
            .expect("find-folder-files parameters");
        let outcome = if self.has_folder_search {
            Ok(json!(self.find_in_folders(&params)))
        } else {
            Err(ResponseError::new(
                lsp::ErrorCodes::MethodNotFound,
                "Unhandled method",
            ))
        };

        Message::Response(Response {
            id: Some(request.id.clone()),
            outcome,
        })
    }

    fn find_in_folders(&mut self, params: &FindFolderFilesRequest) -> Vec<String> {
        let root = Uri::parse(ROOT).expect("the root URI");
        let paths: Vec<String> = params
            .uris
            .iter()
            .filter(|uri| {
                let prefix = format!("{uri}/");

                self.files.keys().any(|key| key.starts_with(&prefix))
            })
            .filter_map(|uri| {
                let uri = Uri::parse(uri).expect("a folder URI");

                FilePattern::find_relative_path(std::slice::from_ref(&root), &uri)
                    .map(str::to_owned)
            })
            .collect();
        let folder_glob = match paths.as_slice() {
            [] => return Vec::new(),
            [path] => path.clone(),
            _ => format!("{{{}}}", paths.join(",")),
        };
        let glob = format!("{folder_glob}/{}", params.include);
        let uris = self
            .find(&glob, params.exclude.as_deref())
            .into_iter()
            .cloned()
            .collect();

        self.folder_search_globs.push(glob);

        uris
    }

    pub fn handle(&mut self, message: Message) -> Option<Message> {
        match message {
            Message::Response(response) => {
                self.responses
                    .insert(response.id.clone().expect("an id"), response);

                None
            }
            Message::Notification(notification) => {
                if notification.method == lsp::PublishDiagnosticsNotification::METHOD.as_str() {
                    let params: lsp::PublishDiagnosticsParams =
                        serde_json::from_value(notification.params).expect("diagnostics");

                    self.published_uris.push(params.uri.0.clone());
                    self.diagnostic_versions.push(params.version);
                    self.diagnostics.insert(params.uri.0, params.diagnostics);
                } else if notification.method == lsp::ShowMessageNotification::METHOD.as_str() {
                    let params: lsp::ShowMessageParams =
                        serde_json::from_value(notification.params).expect("a message");

                    self.messages.push(params.message);
                }

                None
            }
            Message::Request(request) => {
                self.requests.push(request.method.clone());

                let method = request.method.as_str();

                if method == lsp::RegistrationRequest::METHOD.as_str()
                    || method == lsp::UnregistrationRequest::METHOD.as_str()
                {
                    self.registrations
                        .push((request.method.clone(), request.params.clone()));
                }

                if method == FileRead::METHOD.as_str() {
                    if !self.automatic_read_responses {
                        self.pending_requests.push(request);

                        return None;
                    }

                    return Some(self.read(&request));
                }

                if method == FolderSearch::METHOD.as_str() {
                    self.folder_searches.push(
                        request
                            .params::<FolderSearch>()
                            .expect("find-folder-files parameters")
                            .uris,
                    );

                    if !self.automatic_folder_search_responses {
                        self.folder_search_requests.push(request);

                        return None;
                    }

                    return Some(self.search_folders(&request));
                }

                let result = if method == FileSearch::METHOD.as_str() {
                    let params = request
                        .params::<FileSearch>()
                        .expect("find-files parameters");

                    self.file_searches.push(params.include.clone());
                    self.file_search_exclusions.push(params.exclude.clone());

                    json!(self.find(&params.include, params.exclude.as_deref()))
                } else if method == lsp::ConfigurationRequest::METHOD.as_str() {
                    json!([self.settings.clone()])
                } else {
                    Value::Null
                };

                Some(Message::Response(Response {
                    id: Some(request.id),
                    outcome: Ok(result),
                }))
            }
        }
    }

    fn find(&self, include: &str, exclude: Option<&str>) -> Vec<&String> {
        if self.ignores_search_patterns {
            return self.files.keys().collect();
        }

        let pattern = FilePattern::new(include, exclude).expect("an include glob");
        let root = [Uri::parse(ROOT).expect("the root URI")];

        self.files
            .keys()
            .filter(|key| {
                let uri = Uri::parse(key).expect("a file URI");

                FilePattern::find_relative_path(&root, &uri)
                    .is_some_and(|relative| pattern.includes_file(relative))
            })
            .collect()
    }

    fn read(&self, request: &Request) -> Message {
        let params = request.params::<FileRead>().expect("read-file parameters");

        Message::Response(Response {
            id: Some(request.id.clone()),
            outcome: Ok(json!(self.files.get(&params.uri))),
        })
    }

    pub fn request_value(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<Value, greybel_lsp::ResponseError> {
        let id = RequestId::Number(self.next_id);

        self.next_id += 1;
        self.send(Message::Request(Request {
            id: id.clone(),
            method: method.to_owned(),
            params,
        }));

        self.responses.remove(&id).expect("a response").outcome
    }

    pub fn request<R: lsp::Request>(&mut self, params: Value) -> R::Result {
        let value = self
            .request_value(R::METHOD.as_str(), params)
            .unwrap_or_else(|error| panic!("{} failed: {error:?}", R::METHOD.as_str()));

        serde_json::from_value(value).expect("a result")
    }

    pub fn notify_value(&mut self, method: &str, params: Value) {
        self.send(Message::Notification(Notification {
            method: method.to_owned(),
            params,
        }));
    }

    pub fn open(&mut self, path: &str, text: &str) {
        self.open_as(path, text, "greyscript");
    }

    pub fn open_as(&mut self, path: &str, text: &str, language: &str) {
        self.notify_value(
            lsp::DidOpenTextDocumentNotification::METHOD.as_str(),
            create_did_open_params(&create_uri(path), language, text),
        );
    }

    pub fn change(&mut self, path: &str, version: i32, changes: &Value) {
        self.send(create_change(path, version, changes));
    }

    pub fn close(&mut self, path: &str) {
        self.notify_value(
            lsp::DidCloseTextDocumentNotification::METHOD.as_str(),
            json!({ "textDocument": { "uri": create_uri(path) } }),
        );
    }

    pub fn collect_codes(&self, path: &str) -> Vec<String> {
        self.diagnostics
            .get(&create_uri(path))
            .map(|diagnostics| {
                diagnostics
                    .iter()
                    .map(|diagnostic| match &diagnostic.code {
                        Some(lsp::Code::String(code)) => code.clone(),
                        other => format!("{other:?}"),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn create_position_params(path: &str, line: u32, character: u32) -> Value {
        json!({ "textDocument": { "uri": create_uri(path) }, "position": { "line": line, "character": character } })
    }

    pub fn document_symbols(&mut self, path: &str) -> Vec<lsp::DocumentSymbol> {
        let symbols = self.request::<lsp::DocumentSymbolRequest>(
            json!({ "textDocument": { "uri": create_uri(path) } }),
        );
        let Some(lsp::DocumentSymbolResponse::DocumentSymbolList(symbols)) = symbols else {
            panic!("symbols");
        };

        symbols
    }

    pub fn completion(
        &mut self,
        path: &str,
        line: u32,
        character: u32,
        label: &str,
    ) -> lsp::CompletionItem {
        let items = self
            .request::<lsp::CompletionRequest>(Self::create_position_params(path, line, character));
        let Some(lsp::CompletionResponse::CompletionItemList(items)) = items else {
            panic!("items");
        };

        items
            .into_iter()
            .find(|item| item.label == label)
            .unwrap_or_else(|| panic!("no completion {label}"))
    }
}

pub fn create_initialized() -> Message {
    Message::Notification(Notification {
        method: lsp::InitializedNotification::METHOD.as_str().to_owned(),
        params: json!({}),
    })
}

pub fn create_cancellation(id: &RequestId) -> Message {
    Message::Notification(Notification {
        method: lsp::CancelNotification::METHOD.as_str().to_owned(),
        params: json!({ "id": id }),
    })
}

pub fn create_change(path: &str, version: i32, changes: &Value) -> Message {
    Message::Notification(Notification {
        method: lsp::DidChangeTextDocumentNotification::METHOD
            .as_str()
            .to_owned(),
        params: json!({ "textDocument": { "uri": create_uri(path), "version": version }, "contentChanges": changes }),
    })
}

pub fn create_lsp_position(line: u32, character: u32) -> lsp::Position {
    lsp::Position { line, character }
}

pub fn create_insertion(line: u32, character: u32, text: &str) -> Value {
    json!([{
        "range": {
            "start": { "line": line, "character": character },
            "end": { "line": line, "character": character }
        },
        "text": text
    }])
}

pub const LIBRARY: &str = "// Says hello.
// @param {string} name
// @returns {string}
greet = function(name)
  return \"hello \" + name
end function
";

pub const MODULE_ENTRY: &str = "#import lib from \"lib.src\"\nlib.create\n";

pub const MODULE_LIBRARY: &str = "label = \"module\"\ncreate = function\n  progress = function\n    print label\n  end function\n  progress\nend function\nmodule.exports = { \"create\": @create }\n";

pub const MAIN: &str = "#include \"lib/greet.src\"
message = greet(\"you\")
print message
";

pub fn create_project() -> Client {
    Client::start(&[("lib/greet.src", LIBRARY), ("main.src", MAIN)])
}

#[derive(Clone, Default)]
pub struct AnalysisLog {
    count: Arc<AtomicUsize>,
    interruption: Arc<Mutex<Option<(InputMonitor, Message)>>>,
}

impl AnalysisLog {
    pub fn create_database(&self) -> Database {
        let log = self.clone();

        Database::with_events(move |event| {
            if let EventKind::WillExecute { database_key } = event.kind
                && format!("{database_key:?}").starts_with("analysis(")
            {
                log.count.fetch_add(1, Ordering::SeqCst);

                if let Some((monitor, message)) =
                    log.interruption.lock().expect("unpoisoned").take()
                {
                    monitor.observe(&message);
                }
            }
        })
    }

    pub fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// `monitor` observes `message` when the next analysis starts.
    pub fn interrupt(&self, monitor: InputMonitor, message: Message) {
        *self.interruption.lock().expect("unpoisoned") = Some((monitor, message));
    }
}

/// `shared.src` belongs to the programs `a.src` and `b.src`; `small.src` to none but its own.
pub fn create_project_with_common_file(log: &AnalysisLog) -> Client {
    let mut client = Client::new(&[
        ("shared.src", "shared = 1\n"),
        ("a.src", "#include \"shared.src\"\na = shared\n"),
        ("b.src", "#include \"shared.src\"\nb = shared\n"),
        ("small.src", "small = 1\n"),
    ]);

    client.server = Server::with_database(log.create_database());
    client.initialize();

    client
}

pub fn create_client_before_initialize() -> Client {
    let mut client = Client::new(&[]);
    let _ = client.request_value(
        lsp::HoverRequest::METHOD.as_str(),
        Client::create_position_params("main.src", 0, 0),
    );

    client
}

pub fn create_client_after_unknown_method() -> Client {
    let mut client = create_client_before_initialize();

    client.initialize();

    let _ = client.request_value("textDocument/unknown", json!({}));

    client
}

pub fn create_client_after_shutdown() -> Client {
    let mut client = create_client_after_unknown_method();

    client
        .request_value(lsp::ShutdownRequest::METHOD.as_str(), Value::Null)
        .expect("shuts down");

    client
}

pub fn create_project_with_missing_reference() -> Client {
    let mut client = create_project();

    client.open("main.src", "print missing\n");

    client
}

pub fn create_project_with_defined_reference() -> Client {
    let mut client = create_project_with_missing_reference();

    client.change("main.src", 2, &create_insertion(0, 0, "missing = 1\n"));

    client
}

pub fn create_project_without_new_diagnostics() -> Client {
    let mut client = create_project_with_defined_reference();

    client.change("main.src", 3, &create_insertion(1, 13, " "));

    client
}

pub fn create_project_with_emoji() -> Client {
    let mut client = create_project();

    client.open("main.src", "s = \"😀\"\nprint s\n");

    client
}

pub fn change_after_emoji(client: &mut Client) {
    client.change("main.src", 2, &create_insertion(0, 7, "!"));
}

pub fn create_client_with_deferred_reads() -> Client {
    let mut client = Client::new(&[("lib/greet.src", LIBRARY)]);

    client.automatic_read_responses = false;
    client.initialize();

    client
}

pub fn create_client_with_edit_during_read() -> Client {
    let mut client = create_client_with_deferred_reads();

    client.open("main.src", MAIN);

    let new_text = format!("{MAIN}print greet(\"again\")\n");

    client.change("main.src", 2, &json!([{ "text": new_text }]));
    client.automatic_read_responses = true;

    client
}

pub fn create_client_without_library() -> Client {
    let mut client = Client::start(&[]);

    client.open("main.src", MAIN);

    client
}

pub fn create_project_with_greet_completion() -> Client {
    let mut client = create_project();

    client.open("main.src", "#include \"lib/greet.src\"\ng\n");

    client
}

pub fn create_project_with_greet_rename() -> Client {
    let mut client = Client::start(&[
        ("lib/greet.src", LIBRARY),
        ("main.src", MAIN),
        (
            "tool.src",
            "#include \"lib/greet.src\"\nprint greet(\"x\")\n",
        ),
    ]);

    client.open("lib/greet.src", LIBRARY);

    client
}

pub fn rename_greet(new_name: &str) -> Value {
    json!({
        "textDocument": { "uri": create_uri("lib/greet.src") },
        "position": { "line": 3, "character": 1 },
        "newName": new_name
    })
}

pub const SAVE_SLOTS: &str = "export SaveSlots = {}
SaveSlots.create = function(folder)
  slots = new SaveSlots
  slots.folder = folder
  return slots
end function
SaveSlots.delete = function(slot)
  return \"deleted \" + slot
end function
";

pub const SLOT_FILES: [(&str, &str); 3] = [
    ("save_slots.src", SAVE_SLOTS),
    (
        "launcher.src",
        "#import save_slots from \"save_slots.src\"
export Launcher = {}
Launcher.create = function(slots)
  launcher = new Launcher
  launcher.slots = slots
  return launcher
end function
Launcher.delete_slot = function(slot)
  return self.slots.delete(slot)
end function
",
    ),
    (
        "main.src",
        "#import save_slots from \"save_slots.src\"
#import launcher from \"launcher.src\"
slots = save_slots.SaveSlots.create(\"saves\")
window = launcher.Launcher.create(slots)
print window.delete_slot(1)
clear = function(target)
  return target.delete(3)
end function
",
    ),
];

pub fn create_project_with_slots(change_annotations: bool) -> Client {
    let mut client = Client::new(&SLOT_FILES);

    client.change_annotations = change_annotations;
    client.initialize();
    client.open("save_slots.src", SAVE_SLOTS);

    client
}

pub fn rename_delete(new_name: &str) -> Value {
    json!({
        "textDocument": { "uri": create_uri("save_slots.src") },
        "position": { "line": 6, "character": 12 },
        "newName": new_name
    })
}

pub const MENU_MAIN: &str = "#import terminal from \"greybel:terminal\"
Menu = {}
Menu.send = function(message)
  return message
end function
step = function(target)
  return target.send(1)
end function
terminal.move(1, 2)
";

pub fn create_project_with_menu() -> Client {
    let mut client = Client::new(&[("main.src", MENU_MAIN)]);

    client.change_annotations = true;
    client.initialize();
    client.open("main.src", MENU_MAIN);

    client
}

pub fn list_document_edits(edit: &Value) -> Vec<(String, u64, Option<String>)> {
    let mut edits: Vec<(String, u64, Option<String>)> = edit["documentChanges"]
        .as_array()
        .expect("document changes")
        .iter()
        .flat_map(|change| {
            let uri = change["textDocument"]["uri"].as_str().expect("a uri");

            change["edits"]
                .as_array()
                .expect("edits")
                .iter()
                .map(move |edit| {
                    (
                        uri.to_owned(),
                        edit["range"]["start"]["line"].as_u64().expect("a line"),
                        edit["annotationId"].as_str().map(str::to_owned),
                    )
                })
        })
        .collect();

    edits.sort();

    edits
}

pub fn create_project_with_definition_links() -> Client {
    let mut client = Client::new(&[("lib/greet.src", LIBRARY), ("main.src", MAIN)]);

    client.definition_links = true;
    client.initialize();
    client.open("main.src", MAIN);

    client
}

pub fn create_project_with_open_main() -> Client {
    let mut client = create_project();

    client.open("main.src", MAIN);

    client
}

pub fn create_client_with_disabled_features() -> Client {
    Client::with_settings(
        &[],
        json!({
            "features": { "hoverDocumentation": false, "diagnostics": false },
            "source": { "extensions": ["src"] }
        }),
    )
}

pub fn inlay_hints(client: &mut Client) -> Vec<(lsp::Position, String)> {
    let hints = client
        .request::<lsp::InlayHintRequest>(json!({
            "textDocument": { "uri": create_uri("main.src") },
            "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 99, "character": 0 } }
        }))
        .expect("inlay hints");

    hints
        .into_iter()
        .map(|hint| {
            let lsp::Label::String(label) = hint.label else {
                panic!("a text label");
            };

            (hint.position, label)
        })
        .collect()
}
