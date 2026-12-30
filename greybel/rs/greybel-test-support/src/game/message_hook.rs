use std::sync::Arc;

use duplex_channel::{Channel, ChannelOptions};
use duplex_core::Message;
use duplex_provider::Provider;
use duplex_provider_driver_stream::{ProviderStream, StreamDriver, StreamOptions};
use greyhack_message_hook_client::protocol::provider::{
    MessageHook, MessageHookNotification, StatusRpc,
};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use crate::local::run_local;

type HookChannel = Channel<MessageHook, StreamDriver<ProviderStream>>;

pub type Reply = Box<dyn FnOnce(&HookChannel)>;

pub type Handler = Arc<dyn Fn(&MessageHookNotification) -> Vec<Reply> + Send + Sync>;

pub type Push = Box<dyn FnOnce(&HookChannel) + Send>;

enum HookCommand {
    Push(Push),
    Close,
}

pub struct MockMessageHook {
    pub port: u16,
    pub messages: UnboundedReceiver<MessageHookNotification>,
    close: Option<oneshot::Receiver<()>>,
    commands: UnboundedSender<HookCommand>,
}

impl MockMessageHook {
    pub fn create_reply<M>(message: M) -> Reply
    where
        M: Message<Sender = MessageHook>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>
            + 'static,
    {
        Box::new(move |channel| {
            channel.send(&message).unwrap();
        })
    }

    #[must_use]
    pub fn start(handler: Handler, close_after: Option<usize>) -> Self {
        Self::start_on_port(0, handler, close_after)
    }

    /// Port 0 selects a free port.
    #[must_use]
    pub fn start_on_port(port: u16, handler: Handler, close_after: Option<usize>) -> Self {
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();

        listener.set_nonblocking(true).unwrap();

        let port = listener.local_addr().unwrap().port();
        let (sender, messages) = unbounded_channel();
        let (close_notifier, close) = oneshot::channel();
        let (commands, mut command_receiver) = unbounded_channel::<HookCommand>();

        std::thread::spawn(move || {
            run_local(async move {
                let listener = TcpListener::from_std(listener).unwrap();
                let (socket, _) = listener.accept().await.unwrap();
                let transport =
                    ProviderStream::prepare_tcp(socket, StreamOptions::default()).unwrap();
                let mut provider = Provider::<MessageHook, _>::new(
                    transport.transport(),
                    ChannelOptions::default(),
                );
                let (close_sender, mut close_receiver) = unbounded_channel::<()>();
                let count = std::rc::Rc::new(std::cell::Cell::new(0));

                let weak_channel = provider.weak_channel();

                MessageHookNotification::attach(&mut provider, {
                    move |request| {
                        let replies = handler(&request);

                        if let Some(channel) = weak_channel.upgrade() {
                            for reply in replies {
                                reply(&channel);
                            }
                        }

                        let _ = sender.send(request);

                        count.set(count.get() + 1);
                        if close_after == Some(count.get()) {
                            let _ = close_sender.send(());
                        }
                    }
                });

                let channel = provider.listen().unwrap();
                let _transport = transport.start().unwrap();

                // Dropping the `MockMessageHook` does not close the connection.
                let commands = async {
                    while let Some(command) = command_receiver.recv().await {
                        match command {
                            HookCommand::Push(push) => push(&channel),
                            HookCommand::Close => return,
                        }
                    }

                    std::future::pending::<()>().await;
                };

                tokio::select! {
                    _ = close_receiver.recv() => {}
                    _ = channel.close_event() => {}
                    () = commands => {}
                }
            });

            let _ = close_notifier.send(());
        });

        Self {
            port,
            messages,
            close: Some(close),
            commands,
        }
    }

    pub fn push<M>(&self, message: M)
    where
        M: Message<Sender = MessageHook>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>
            + Send
            + 'static,
    {
        let _ = self
            .commands
            .send(HookCommand::Push(Box::new(move |channel| {
                channel.send(&message).unwrap();
            })));
    }

    pub fn close(&self) {
        let _ = self.commands.send(HookCommand::Close);
    }

    pub async fn close_event(&mut self) {
        if let Some(close) = self.close.take() {
            let _ = close.await;
        }
    }

    #[must_use]
    pub fn with_status(
        plugin_version: &'static str,
        is_single_player: bool,
        close_after: Option<usize>,
    ) -> Self {
        Self::with_status_on_port(0, plugin_version, is_single_player, close_after)
    }

    #[must_use]
    pub fn with_status_on_port(
        port: u16,
        plugin_version: &'static str,
        is_single_player: bool,
        close_after: Option<usize>,
    ) -> Self {
        Self::start_on_port(
            port,
            Arc::new(move |request| match request {
                MessageHookNotification::HealthCheckRpc(_) => vec![Self::create_reply(StatusRpc {
                    status: true,
                    has_player_client: true,
                    is_single_player,
                    plugin_version: plugin_version.into(),
                    game_version: "0.9".into(),
                })],
                _ => Vec::new(),
            }),
            close_after,
        )
    }
}
