#![allow(dead_code)]

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use std::{fs, thread};

use greybel_lsp::Uri;
use greybel_test_support::TempFolder;
use greybel_test_support::editor::lsp::{create_did_open_params, initialize_params};
use serde_json::{Value, json};

pub struct Project(TempFolder);

impl Project {
    pub fn new(files: &[(&str, &str)]) -> Self {
        Self(TempFolder::new("greybel-lsp-stdio", files.iter().copied()))
    }

    pub fn root(&self) -> &Path {
        self.0.path()
    }

    pub fn uri(&self, path: &str) -> String {
        Uri::file(&self.root().join(path).to_string_lossy()).to_string()
    }
}

pub fn send(stdin: &mut ChildStdin, message: &Value) {
    let body = serde_json::to_vec(message).expect("serializes");

    write!(stdin, "Content-Length: {}\r\n\r\n", body.len()).expect("writes");
    stdin.write_all(&body).expect("writes");
    stdin.flush().expect("flushes");
}

/// Writes all messages in one batch so they arrive during the first request.
pub fn send_all(stdin: &mut ChildStdin, messages: &[Value]) {
    let mut bytes = Vec::new();

    for message in messages {
        let body = serde_json::to_vec(message).expect("serializes");

        write!(bytes, "Content-Length: {}\r\n\r\n", body.len()).expect("writes");
        bytes.extend_from_slice(&body);
    }

    stdin.write_all(&bytes).expect("writes");
    stdin.flush().expect("flushes");
}

pub fn spawn_message_reader(stdout: impl Read + Send + 'static) -> Receiver<Value> {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);

        loop {
            let mut length = 0;
            let mut line = String::new();

            loop {
                line.clear();
                if reader.read_line(&mut line).expect("reads") == 0 {
                    return;
                }

                let header = line.trim_end();

                if header.is_empty() {
                    break;
                }

                if let Some(value) = header.strip_prefix("Content-Length: ") {
                    length = value.parse().expect("a length");
                }
            }

            let mut body = vec![0; length];

            reader.read_exact(&mut body).expect("reads the body");
            if sender
                .send(serde_json::from_slice(&body).expect("json"))
                .is_err()
            {
                return;
            }
        }
    });

    receiver
}

pub fn receive_first(
    receiver: &Receiver<Value>,
    mut predicate: impl FnMut(&Value) -> bool,
) -> Value {
    loop {
        let message = receiver
            .recv_timeout(Duration::from_secs(120))
            .expect("the server answers in time");

        if predicate(&message) {
            return message;
        }
    }
}

pub struct Session {
    pub project: Project,
    pub child: Child,
    pub stdin: ChildStdin,
    pub receiver: Receiver<Value>,
    pub methods: Vec<String>,
}

impl Session {
    pub fn start(binary: &str) -> Self {
        Self::start_with(binary, &[])
    }

    pub fn start_with(binary: &str, args: &[&str]) -> Self {
        let project = Project::new(&[
            (
                "lib/greet.src",
                "greet = function(name)\n  return \"hi \" + name\nend function\n",
            ),
            (
                "main.src",
                "#include \"lib/greet\"\nprint greet(\"x\")\nprint nope\n",
            ),
            ("node_modules/dep/vendored.src", "vendored = 1\n"),
            (".config/hidden.src", "hidden = 1\n"),
        ]);
        let mut child = Command::new(binary)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("starts");
        let stdin = child.stdin.take().expect("stdin");
        let receiver = spawn_message_reader(child.stdout.take().expect("stdout"));

        Self {
            project,
            child,
            stdin,
            receiver,
            methods: Vec::new(),
        }
    }

    fn request(&mut self, id: u32, method: &str, params: Option<Value>) -> Value {
        let mut message = json!({ "jsonrpc": "2.0", "id": id, "method": method });

        if let Some(params) = params {
            message["params"] = params;
        }

        send(&mut self.stdin, &message);

        self.receive_first(|message| message["id"] == id)
    }

    fn receive_first(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        let methods = &mut self.methods;

        receive_first(&self.receiver, |message| {
            if let Some(method) = message["method"].as_str() {
                methods.push(method.to_owned());
            }

            predicate(message)
        })
    }

    fn notify(&mut self, method: &str, params: Option<Value>) {
        let mut message = json!({ "jsonrpc": "2.0", "method": method });

        if let Some(params) = params {
            message["params"] = params;
        }

        send(&mut self.stdin, &message);
    }

    pub fn initialize(&mut self) -> Value {
        let params = initialize_params(&self.project.uri(""), &json!({}));

        self.request(1, "initialize", Some(params))
    }

    pub fn notify_initialization(&mut self) {
        self.notify("initialized", Some(json!({})));
    }

    pub fn open_main(&mut self) -> Value {
        let main = self.project.uri("main.src");
        let text = fs::read_to_string(self.project.root().join("main.src")).expect("reads");

        self.notify(
            "textDocument/didOpen",
            Some(create_did_open_params(&main, "greyscript", &text)),
        );

        self.receive_first(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == main
        })
    }

    pub fn send_requests_with_cancellations(&mut self) {
        let main = self.project.uri("main.src");
        let mut text = fs::read_to_string(self.project.root().join("main.src")).expect("reads");

        for index in 0..5000 {
            writeln!(
                text,
                "f{index} = function(x)\n\treturn x + {index}\nend function"
            )
            .expect("writes to a string");
        }

        let position =
            json!({ "textDocument": { "uri": main }, "position": { "line": 1, "character": 6 } });
        let mut references = position.clone();

        references["context"] = json!({ "includeDeclaration": true });
        send_all(
            &mut self.stdin,
            &[
                json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": create_did_open_params(&main, "greyscript", &text) }),
                json!({ "jsonrpc": "2.0", "id": 10, "method": "textDocument/hover", "params": position }),
                json!({ "jsonrpc": "2.0", "id": 11, "method": "textDocument/references", "params": references }),
                json!({ "jsonrpc": "2.0", "method": "$/cancelRequest", "params": { "id": 10 } }),
                json!({ "jsonrpc": "2.0", "method": "$/cancelRequest", "params": { "id": 11 } }),
                json!({ "jsonrpc": "2.0", "id": 12, "method": "textDocument/completion", "params": position }),
            ],
        );
    }

    pub fn receive_response(&mut self, id: u32) -> Value {
        self.receive_first(|message| message["id"] == id)
    }

    pub fn configure(&mut self, settings: Value) {
        self.notify(
            "workspace/didChangeConfiguration",
            Some(json!({ "settings": { "greybel": settings } })),
        );
    }

    pub fn request_workspace_symbols(&mut self, query: &str) -> Value {
        self.request(2, "workspace/symbol", Some(json!({ "query": query })))
    }

    pub fn shutdown(&mut self) {
        self.request(3, "shutdown", None);
    }

    pub fn exit(&mut self) -> ExitStatus {
        self.notify("exit", None);

        self.child.wait().expect("exits")
    }
}

pub fn start_initialized_session(binary: &str) -> Session {
    let mut session = Session::start(binary);

    session.initialize();
    session.notify_initialization();

    session
}

pub fn start_session_with_open_main(binary: &str) -> Session {
    let mut session = start_initialized_session(binary);

    session.open_main();

    session
}

pub fn start_session_after_shutdown(binary: &str) -> Session {
    let mut session = start_session_with_open_main(binary);

    session.request_workspace_symbols("greet");
    session.shutdown();

    session
}

pub fn extract_diagnostic_codes(notification: &Value) -> Vec<&str> {
    notification["params"]["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["code"].as_str().expect("a code"))
        .collect()
}
