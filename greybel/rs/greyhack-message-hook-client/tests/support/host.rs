use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use duplex_core::Message;
use greybel_test_support::game::ProxyConnection;
use greybel_test_support::game::headless::Tool;
use greyhack_message_hook_client::protocol::provider::{HealthCheckRpc, MessageHook};
use greyhack_message_hook_client::{Client, ClientOptions};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use typedef_core::{Bytes, FieldAccess, Metadata, Tag, ValueRef};

use super::{IncomingMessage, OutgoingMessage, create_options, create_status_rpc};

pub type GameHandler = Arc<dyn Fn(&Value) -> Vec<Value> + Send + Sync>;

pub struct Host {
    child: Child,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    receiver: Mutex<Option<Receiver<Value>>>,
    pub port: u16,
}

impl Host {
    /// The first .NET proxy translations can exceed 500 ms on busy CI.
    const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

    pub fn start(folder: impl AsRef<Path>) -> Self {
        let tool = Tool::<ProxyConnection>::start(folder.as_ref(), ["proxy"]);
        let (tx, rx) = channel();
        let output = tool.output;

        std::thread::spawn(move || {
            for line in output.map_while(Result::ok) {
                let message: Value = serde_json::from_str(&line).expect("the host writes messages");

                if tx.send(message).is_err() {
                    break;
                }
            }
        });

        Self {
            stdin: Arc::new(Mutex::new(tool.stdin)),
            port: tool.connection.port,
            child: tool.child,
            receiver: Mutex::new(Some(rx)),
        }
    }

    pub async fn connect(
        folder: impl AsRef<Path>,
        handler: GameHandler,
    ) -> (Self, Client, UnboundedReceiver<Value>) {
        let host = Self::start(folder);
        let receiver = host
            .receiver
            .lock()
            .unwrap()
            .take()
            .expect("the host's messages");
        let stdin = Arc::clone(&host.stdin);
        let (tx, rx) = unbounded_channel();

        std::thread::spawn(move || {
            for message in receiver {
                for reply in handler(&message) {
                    write(&stdin, &reply);
                }

                if tx.send(message).is_err() {
                    break;
                }
            }
        });

        let client = host.connect_client().await;

        (host, client, rx)
    }

    pub async fn connect_client(&self) -> Client {
        Client::connect(ClientOptions {
            request_timeout: Self::REQUEST_TIMEOUT,
            ..create_options(self.port)
        })
        .await
        .expect("the client connects")
    }
}

fn write(stdin: &Mutex<Option<ChildStdin>>, message: &Value) {
    let mut stdin = stdin.lock().unwrap();
    let Some(stdin) = stdin.as_mut() else {
        return;
    };
    let mut line = serde_json::to_vec(message).expect("a message writes");

    line.push(b'\n');
    stdin.write_all(&line).expect("the host reads its input");
    stdin.flush().expect("the host reads its input");
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stdin.lock().unwrap().take();
        if self.child.try_wait().ok().flatten().is_none() {
            std::thread::sleep(Duration::from_millis(50));

            let _ = self.child.kill();
        }

        let _ = self.child.wait();
    }
}

pub fn find_game_message_id(tags: &[Tag]) -> i128 {
    Tag::find(tags, "game_message_id")
        .or_else(|| Tag::find(tags, "plugin_message_id"))
        .and_then(Tag::integer)
        .expect("a message of the protocol has a game id")
}

pub fn is<T: Metadata>(message: &Value) -> bool {
    message["method"].as_i64().map(i128::from) == Some(find_game_message_id(T::TAGS))
}

pub fn extract_values<T: Metadata>(message: &Value) -> HashMap<&'static str, Value> {
    T::FIELDS
        .iter()
        .enumerate()
        .map(|(index, field)| (field.name, message["params"][index].clone()))
        .collect()
}

pub fn encode<T: Metadata + FieldAccess>(message: &T) -> Value {
    let mut game = Map::new();

    game.insert("method".into(), json!(find_game_message_id(T::TAGS)));
    game.insert(
        "params".into(),
        Value::Array(
            message
                .fields()
                .iter()
                .map(|field| {
                    to_json(
                        &message
                            .find_field(field.name)
                            .expect("a field of the message"),
                    )
                })
                .collect(),
        ),
    );

    Value::Object(game)
}

fn to_json(value: &ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Bool(value) => json!(value),
        ValueRef::Integer(value) => json!(value),
        ValueRef::Float(value) => json!(value),
        ValueRef::Char(value) => json!(value.to_string()),
        ValueRef::Text(value) => json!(value),
        ValueRef::Bytes(value) => json!(BASE64.encode(value)),
        ValueRef::List(items) => Value::Array(items.iter().map(to_json).collect()),
        ValueRef::Record(entries) => Value::Object(
            entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), to_json(value)))
                .collect(),
        ),
        ValueRef::Struct(fields) => Value::Object(
            fields
                .fields()
                .iter()
                .map(|field| {
                    let name = Tag::find(field.tags, "game_field_name")
                        .and_then(Tag::text)
                        .unwrap_or(field.name);
                    let value = fields
                        .find_field(field.name)
                        .expect("a field of the struct");

                    (name.to_owned(), to_json(&value))
                })
                .collect(),
        ),
        ValueRef::Member { value, .. } => json!(value),
        ValueRef::Variant { name, .. } => json!(name),
    }
}

impl IncomingMessage for Value {
    fn is<T: Metadata>(&self) -> bool {
        is::<T>(self)
    }

    fn text<T: Metadata>(&self, name: &str) -> Option<Cow<'static, str>> {
        if !is::<T>(self) {
            return None;
        }

        let value = &extract_values::<T>(self)[name];
        let text = value
            .as_str()
            .unwrap_or_else(|| panic!("expected the text field {name}, got {value}"));

        Some(text.to_owned().into())
    }

    fn bytes<T: Metadata>(&self, name: &str) -> Bytes {
        let value = &extract_values::<T>(self)[name];

        Bytes(
            BASE64
                .decode(value.as_str().expect("base64 text"))
                .expect("valid base64"),
        )
    }
}

impl OutgoingMessage for Value {
    fn create_message<M>(message: M) -> Self
    where
        M: Message<Sender = MessageHook> + Metadata + FieldAccess + 'static,
    {
        encode(&message)
    }
}

pub fn handle_game_status(message: &Value) -> Vec<Value> {
    if !is::<HealthCheckRpc>(message) {
        return Vec::new();
    }

    vec![encode(&create_status_rpc())]
}
