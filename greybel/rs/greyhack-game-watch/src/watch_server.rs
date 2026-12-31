use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::future::pending;
use std::io;
use std::rc::Rc;
use std::time::Duration;

use duplex_channel::{ChannelOptions, ConnectionEnd, NextMessage, Responder};
use duplex_provider::{ListenError, Provider, ProviderChannel};
use duplex_provider_driver_stream::{ProviderStream, StreamDriver, StreamOptions};
use duplex_transport::{StartError, Transport};
use greybel_daemon_client::{NativeDriver, TaskReporter};
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::game_link::GameLink;
use crate::protocol::{GameState, GameStateChange, WatchGame, Watcher, WatcherRouter};

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("the game watch can't listen on 127.0.0.1: {0}")]
    Bind(#[source] io::Error),
    #[error("the connection to the daemon can't start: {0}")]
    Supervision(#[source] StartError),
}

type ConnectionDriver = StreamDriver<ProviderStream>;
type WatchRequest = (u64, Responder<GameState, Infallible>);

struct ConnectionTable {
    channels: RefCell<HashMap<u64, ProviderChannel<Watcher, ConnectionDriver>>>,
    next_connection_id: Cell<u64>,
    watchers: RefCell<HashSet<u64>>,
    connection_activity: Notify,
}

struct WatchRouter {
    connection_id: u64,
    requests: UnboundedSender<WatchRequest>,
}

impl WatcherRouter for WatchRouter {
    fn handle_watch_game(
        &self,
        _message: WatchGame,
        responder: Responder<GameState, Infallible>,
        _next: NextMessage<WatchGame>,
    ) {
        let _ = self.requests.send((self.connection_id, responder));
    }
}

pub struct WatchServer {
    game_port: u16,
    idle_timeout: Duration,
    listener: TcpListener,
}

impl WatchServer {
    const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

    pub async fn bind(game_port: u16, idle_timeout: Duration) -> Result<Self, ServeError> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(ServeError::Bind)?;

        Ok(Self {
            game_port,
            idle_timeout,
            listener,
        })
    }

    pub fn endpoint(&self) -> Result<String, ServeError> {
        let address = self.listener.local_addr().map_err(ServeError::Bind)?;

        Ok(address.to_string())
    }

    /// Without `reporter`, nothing stops the server but the idle timeout.
    pub async fn serve(self, reporter: Option<&TaskReporter<NativeDriver>>) {
        let connections = Rc::new(ConnectionTable {
            channels: RefCell::default(),
            next_connection_id: Cell::new(0),
            watchers: RefCell::default(),
            connection_activity: Notify::new(),
        });
        let (requests, mut request_receiver) = unbounded_channel::<WatchRequest>();

        if let Some(reporter) = reporter {
            let connections = Rc::clone(&connections);

            reporter.subscribe_retention(move || connections.connection_activity.notify_waiters());
        }

        let accepts = async {
            loop {
                let Ok((stream, _)) = self.listener.accept().await else {
                    tokio::time::sleep(Self::ACCEPT_RETRY_DELAY).await;

                    continue;
                };

                if let Ok(transport) = ProviderStream::prepare_tcp(stream, StreamOptions::default())
                    && Self::attach(&connections, transport.transport(), requests.clone()).is_ok()
                {
                    let _ = transport.start();
                }
            }
        };
        let watch = async {
            let mut link = GameLink::open(self.game_port).await;

            loop {
                tokio::select! {
                    Some((connection_id, responder)) = request_receiver.recv() => {
                        if !link.is_connected() && link.connect_once().await {
                            Self::broadcast(&connections, link.state());
                        }

                        if connections.channels.borrow().contains_key(&connection_id) {
                            connections.watchers.borrow_mut().insert(connection_id);
                        }

                        responder.respond(link.state().clone());
                    }
                    has_state_change = link.receive_change() => {
                        if has_state_change {
                            Self::broadcast(&connections, link.state());
                        }
                    }
                }
            }
        };
        let stop = async {
            match reporter {
                Some(reporter) => reporter.await_stop_request().await,
                None => pending().await,
            }
        };

        tokio::select! {
            () = accepts => {}
            () = watch => {}
            () = Self::wait_for_idle(&connections, self.idle_timeout, reporter) => {}
            () = stop => {}
        }
    }

    fn attach(
        connections: &Rc<ConnectionTable>,
        transport: &Transport<ConnectionDriver>,
        requests: UnboundedSender<WatchRequest>,
    ) -> Result<(), ListenError> {
        let mut provider = Provider::new(transport, ChannelOptions::default());
        let connection_id = connections.next_connection_id.get();

        connections.next_connection_id.set(connection_id + 1);
        provider.subscribe_close({
            let connections = Rc::downgrade(connections);

            move |_: &ConnectionEnd| {
                let Some(connections) = connections.upgrade() else {
                    return;
                };

                connections.watchers.borrow_mut().remove(&connection_id);

                let channel = connections.channels.borrow_mut().remove(&connection_id);

                drop(channel);
                connections.connection_activity.notify_waiters();
            }
        });
        WatchRouter {
            connection_id,
            requests,
        }
        .attach(&mut provider);

        let channel = provider.listen()?;

        connections
            .channels
            .borrow_mut()
            .insert(connection_id, channel);
        connections.connection_activity.notify_waiters();

        Ok(())
    }

    fn broadcast(connections: &ConnectionTable, state: &GameState) {
        let change = GameStateChange {
            state: state.clone(),
        };

        let channels = connections.channels.borrow();

        for watcher in connections.watchers.borrow().iter() {
            if let Some(channel) = channels.get(watcher) {
                let _ = channel.send(&change);
            }
        }
    }

    /// The daemon retains a service while a client prepares to connect to it.
    async fn wait_for_idle(
        connections: &ConnectionTable,
        timeout: Duration,
        reporter: Option<&TaskReporter<NativeDriver>>,
    ) {
        let is_retained = || reporter.is_some_and(TaskReporter::is_retained);

        loop {
            let connection_activity = connections.connection_activity.notified();
            let mut connection_activity = std::pin::pin!(connection_activity);

            connection_activity.as_mut().enable();
            if !connections.channels.borrow().is_empty() || is_retained() {
                connection_activity.await;
                continue;
            }

            tokio::select! {
                () = tokio::time::sleep(timeout) => {
                    if connections.channels.borrow().is_empty()
                        && reporter.is_none_or(TaskReporter::stop_unless_active)
                    {
                        return;
                    }
                }
                () = connection_activity => {}
            }
        }
    }
}
