#![allow(dead_code)]

pub mod game;
pub mod host;
pub mod older_hook;

use std::borrow::Cow;
use std::time::Duration;

use duplex_core::Message;
pub use greybel_test_support::game::message_hook::{Handler, MockMessageHook, Reply};
use greyhack_message_hook_client::protocol::provider::{
    ContextBreakpointRpc, ContextCompletionRpc, ContextCreationRpc, ContextStepRpc,
    CreateContextRpc, DeployCompletionRpc, DeployInputRpc, DeployProgressRpc, DeployPromptRpc,
    DeploySessionRpc, DisposeDeploySessionRpc, MessageHook, MessageHookNotification,
    PrintSentClientRpc, RoutersCercanosClientRpc, StatusRpc,
};
use greyhack_message_hook_client::{
    Client, ClientOptions, Context, ContextOptions, GreybelNotification, Payload, StepMode,
};
use tokio::sync::mpsc::UnboundedReceiver;
use typedef_core::{Bytes, FieldAccess, Metadata, ValueRef};

pub const PID: i32 = 4242;

pub fn start_mock_server(
    handler: Handler,
    close_after: Option<usize>,
) -> (u16, UnboundedReceiver<MessageHookNotification>) {
    let hook = MockMessageHook::start(handler, close_after);

    (hook.port, hook.messages)
}

pub fn create_options(port: u16) -> ClientOptions {
    ClientOptions {
        connect_attempts: 1,
        retry_delay: Duration::from_millis(10),
        request_timeout: Duration::from_millis(500),
        ..ClientOptions::with_port(port)
    }
}

pub async fn connect(
    handler: Handler,
    close_after: Option<usize>,
) -> (Client, UnboundedReceiver<MessageHookNotification>) {
    let (port, rx) = start_mock_server(handler, close_after);
    let client = Client::connect(create_options(port)).await.unwrap();

    (client, rx)
}

pub async fn connect_context(
    handler: Handler,
) -> (Client, Context, UnboundedReceiver<MessageHookNotification>) {
    let (client, rx) = connect(handler, None).await;
    let context = client
        .create_context(create_context_options())
        .await
        .unwrap();

    (client, context, rx)
}

pub async fn receive_messages<T>(rx: &mut UnboundedReceiver<T>, count: usize) -> Vec<T> {
    let mut requests = Vec::with_capacity(count);

    for _ in 0..count {
        requests.push(rx.recv().await.unwrap());
    }

    requests
}

pub trait IncomingMessage {
    fn is<T: Metadata>(&self) -> bool;

    fn text<T: Metadata>(&self, name: &str) -> Option<Cow<'static, str>>;

    fn bytes<T: Metadata>(&self, name: &str) -> Bytes;
}

pub trait OutgoingMessage {
    fn create_message<M>(message: M) -> Self
    where
        M: Message<Sender = MessageHook>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>
            + Metadata
            + FieldAccess
            + 'static;
}

impl IncomingMessage for MessageHookNotification {
    fn is<T: Metadata>(&self) -> bool {
        self.tags() == T::TAGS
    }

    fn text<T: Metadata>(&self, name: &str) -> Option<Cow<'static, str>> {
        if !self.is::<T>() {
            return None;
        }

        match self.find_field(name) {
            Some(ValueRef::Text(text)) => Some(text.to_owned().into()),
            value => panic!("expected the text field {name}, got {value:?}"),
        }
    }

    fn bytes<T: Metadata>(&self, name: &str) -> Bytes {
        match self.find_field(name) {
            Some(ValueRef::Bytes(bytes)) => Bytes(bytes.to_vec()),
            value => panic!("expected the bytes field {name}, got {value:?}"),
        }
    }
}

impl OutgoingMessage for Reply {
    fn create_message<M>(message: M) -> Self
    where
        M: Message<Sender = MessageHook>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>
            + Metadata
            + FieldAccess
            + 'static,
    {
        MockMessageHook::create_reply(message)
    }
}

pub fn create_status_rpc() -> StatusRpc<'static> {
    StatusRpc {
        status: true,
        has_player_client: true,
        is_single_player: false,
        plugin_version: "1.2.3".into(),
        game_version: "0.9".into(),
    }
}

pub fn create_status() -> Reply {
    MockMessageHook::create_reply(create_status_rpc())
}

pub fn create_deploy_replies<I: IncomingMessage, O: OutgoingMessage>(request: &I) -> Vec<O> {
    if let Some(session_id) = request.text::<DeploySessionRpc>("session_id") {
        return vec![
            O::create_message(DeployProgressRpc {
                session_id: session_id.clone(),
                line: Bytes::from_text("started"),
            }),
            O::create_message(DeployPromptRpc {
                session_id,
                line: Bytes::from_text("ready"),
            }),
        ];
    }

    if let Some(session_id) = request.text::<DeployInputRpc>("session_id") {
        let input = request.bytes::<DeployInputRpc>("input").decode_text();

        if input.is_empty() {
            return vec![O::create_message(DeployCompletionRpc {
                session_id,
                error_message: "".into(),
                output: Bytes::from_text("done"),
            })];
        }

        return vec![
            O::create_message(DeployProgressRpc {
                session_id: session_id.clone(),
                line: Bytes::from_text(format!("ran {input}").as_str()),
            }),
            O::create_message(DeployPromptRpc {
                session_id,
                line: Bytes::from_text(format!("after {input}").as_str()),
            }),
        ];
    }

    if let Some(session_id) = request.text::<DisposeDeploySessionRpc>("session_id") {
        return vec![O::create_message(DeployCompletionRpc {
            session_id,
            error_message: "The deploy session was stopped".into(),
            output: Bytes::default(),
        })];
    }

    Vec::new()
}

pub fn handle_deploy(request: &MessageHookNotification) -> Vec<Reply> {
    create_deploy_replies(request)
}

pub fn handle_eager_context(request: &MessageHookNotification) -> Vec<Reply> {
    match request {
        MessageHookNotification::CreateContextRpc(r) => vec![
            MockMessageHook::create_reply(ContextCreationRpc {
                context_id: r.context_id.clone(),
                terminal_pid: PID,
                streaming_modes: None,
            }),
            MockMessageHook::create_reply(PrintSentClientRpc {
                zip_output: Bytes::from_text("at once"),
                replace_text: false,
                window_pid: PID,
            }),
        ],
        _ => Vec::new(),
    }
}

pub const CONTEXT_STEP_EVENTS: [&str; 4] = [
    "PrintSentClientRpc",
    "ContextBreakpointRpc",
    "RoutersCercanosClientRpc",
    "ContextCompletionRpc",
];

pub fn create_context_replies<I: IncomingMessage, O: OutgoingMessage>(request: &I) -> Vec<O> {
    if let Some(context_id) = request.text::<CreateContextRpc>("context_id") {
        return vec![O::create_message(ContextCreationRpc {
            context_id,
            terminal_pid: PID,
            streaming_modes: None,
        })];
    }

    let Some(context_id) = request.text::<ContextStepRpc>("context_id") else {
        return Vec::new();
    };

    vec![
        O::create_message(PrintSentClientRpc {
            zip_output: Bytes::from_text("hello"),
            replace_text: false,
            window_pid: PID,
        }),
        O::create_message(PrintSentClientRpc {
            zip_output: Bytes::from_text("not mine"),
            replace_text: false,
            window_pid: 1,
        }),
        O::create_message(ContextBreakpointRpc {
            context_id: context_id.clone(),
            filepath: "/a.src".into(),
            line_num: 3,
            frames: Bytes::default(),
            globals: Bytes::default(),
            breakpoint: true,
        }),
        O::create_message(RoutersCercanosClientRpc {
            zip_helper_routers: Bytes::from_text(
                &serde_json::json!([{ "bssid": "AA", "essid": "net", "distancia": 0.1 }])
                    .to_string(),
            ),
            terminal_pid: PID,
            is_lan: false,
            orig_public_ip: "".into(),
            bssid: "AA".into(),
            essid: "net".into(),
            max_acks: 9000,
        }),
        O::create_message(ContextCompletionRpc {
            context_id,
            is_failed: false,
            covered_microseconds: None,
        }),
    ]
}

pub fn handle_context(request: &MessageHookNotification) -> Vec<Reply> {
    create_context_replies(request)
}

pub fn create_context_options() -> ContextOptions {
    let mut options = ContextOptions::new("print 1", "/a.src", "/");

    options.params = vec!["a".to_owned()];

    options
}

pub async fn run_line(context: &Context) -> Vec<&'static str> {
    let mut events = context.events();

    context.step(StepMode::Into).await.unwrap();

    let mut names = Vec::new();

    while let Some(notification) = events.receive().await {
        names.push(notification.name());

        if matches!(notification, GreybelNotification::ContextCompletionRpc(_)) {
            break;
        }
    }

    names
}
