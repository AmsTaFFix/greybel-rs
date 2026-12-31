use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel};
use duplex_client_driver_stream::{ClientStream, StreamDriver, StreamOptions};
use duplex_transport::Transport;
use greyhack_game_watch::WatchServer;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::bindings::game_watch_client::{
    Editor, EditorChannel, EditorNotification, GameState, WatchGame,
};

pub struct Watcher {
    channel: ClientChannel<Editor, StreamDriver<ClientStream>>,
    changes: UnboundedReceiver<GameState>,
    _transport: Transport<StreamDriver<ClientStream>>,
}

impl Watcher {
    const CHANGE_TIMEOUT: Duration = Duration::from_secs(10);

    pub async fn connect(endpoint: &str) -> Self {
        let stream = TcpStream::connect(endpoint).await.expect("a connection");
        let transport =
            ClientStream::prepare_tcp(stream, StreamOptions::default()).expect("a transport");
        let mut client = Client::<Editor, _>::new(transport.transport(), ChannelOptions::default());
        let (sender, changes) = unbounded_channel();

        EditorNotification::attach(&mut client, move |notification| {
            let EditorNotification::GameStateChange(change) = notification;
            let _ = sender.send(change.state);
        });

        Self {
            channel: client.connect().expect("the editor connects"),
            changes,
            _transport: transport.start().expect("the transport starts"),
        }
    }

    pub async fn watch(&self) -> GameState {
        self.channel
            .send_watch_game(&WatchGame {})
            .expect("a request")
            .await
            .expect("the game's state")
    }

    pub async fn receive_change(&mut self) -> GameState {
        self.receive_change_within(Self::CHANGE_TIMEOUT).await
    }

    pub async fn receive_change_within(&mut self, timeout: Duration) -> GameState {
        tokio::time::timeout(timeout, self.changes.recv())
            .await
            .expect("a change in time")
            .expect("an open channel")
    }

    pub async fn start_server(game_port: u16, idle_timeout: Duration) -> String {
        let server = WatchServer::bind(game_port, idle_timeout)
            .await
            .expect("a listener");
        let endpoint = server.endpoint().expect("an endpoint");

        tokio::task::spawn_local(server.serve(None));

        endpoint
    }
}
