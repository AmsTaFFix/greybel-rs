use std::cell::Cell;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel};
use duplex_client_driver_worker::process::{Exit, Process, ProcessThread};
use duplex_transport::Transport;
use tokio::sync::{Notify, mpsc};
use tokio::task;

use super::StartError;
use super::event::{EVENTS, Event, LoadFailure, LogLevel};
use super::frame::FrameTable;
use super::renderer_process::RendererProcess;
use crate::protocol::bridge::{Bridge as BridgePeer, BridgeNotification};
use crate::protocol::{BridgeDriver, Delivery};

pub struct Connection {
    deliveries: mpsc::UnboundedSender<Delivery<BridgePeer, BridgeDriver>>,
    thread: ProcessThread<BridgeDriver, Session>,
    active: Arc<AtomicBool>,
    frames: Arc<FrameTable>,
}

impl Connection {
    const START_TIMEOUT: Duration = Duration::from_secs(20);
    /// After this, the renderer is killed: a page's script may block it.
    const STOP_TIMEOUT: Duration = Duration::from_secs(2);

    pub fn open(
        folder: &Path,
        frames: Arc<FrameTable>,
        deliveries: Vec<Delivery<BridgePeer, BridgeDriver>>,
    ) -> Result<Self, StartError> {
        let active = Arc::new(AtomicBool::new(false));
        let (delivery_sender, delivery_receiver) = mpsc::unbounded_channel();
        let thread = ProcessThread::start("greyhack-browser", {
            let folder = folder.to_owned();
            let frames = Arc::clone(&frames);
            let active = Arc::clone(&active);

            move || {
                let process = RendererProcess::spawn(&folder)?;
                let session =
                    Session::attach(process.transport(), frames, active, delivery_receiver)?;

                Ok((process, session))
            }
        })
        .map_err(StartError::Spawn)?;

        thread
            .caller()
            .call_sync(Session::start)
            .map_err(StartError::Thread)??;

        for delivery in deliveries {
            let _ = delivery_sender.send(delivery);
        }

        Ok(Self {
            deliveries: delivery_sender,
            thread,
            active,
            frames,
        })
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn send(&self, delivery: Delivery<BridgePeer, BridgeDriver>) -> bool {
        self.is_active() && self.deliveries.send(delivery).is_ok()
    }

    pub fn stop(self) {
        self.active.store(false, Ordering::SeqCst);

        match self.thread.stop(Self::STOP_TIMEOUT) {
            Ok(Exit { is_kill: true, .. }) => EVENTS.log(
                LogLevel::Warning,
                "the renderer did not exit in time and was killed",
            ),
            Ok(_) => {}
            Err(error) => EVENTS.log(
                LogLevel::Warning,
                format!("the renderer did not stop: {error}"),
            ),
        }

        self.frames.clear();
    }
}

struct Session {
    channel: ClientChannel<BridgePeer, BridgeDriver>,
    ready: Rc<Notify>,
    deliveries: Cell<Option<mpsc::UnboundedReceiver<Delivery<BridgePeer, BridgeDriver>>>>,
    frames: Arc<FrameTable>,
    active: Arc<AtomicBool>,
}

impl Session {
    fn attach(
        transport: &Transport<BridgeDriver>,
        frames: Arc<FrameTable>,
        active: Arc<AtomicBool>,
        deliveries: mpsc::UnboundedReceiver<Delivery<BridgePeer, BridgeDriver>>,
    ) -> io::Result<Self> {
        let mut client = Client::<BridgePeer, _>::new(transport, ChannelOptions::default());
        let ready = Rc::new(Notify::new());

        BridgeNotification::attach(&mut client, {
            let frames = Arc::clone(&frames);
            let ready = Rc::clone(&ready);

            move |notification| {
                if matches!(notification, BridgeNotification::Ready(_)) {
                    ready.notify_one();
                } else {
                    Self::receive(notification, &frames);
                }
            }
        });

        Ok(Self {
            channel: client.connect().map_err(io::Error::other)?,
            ready,
            deliveries: Cell::new(Some(deliveries)),
            frames,
            active,
        })
    }

    async fn start(state: Rc<(Process<BridgeDriver>, Self)>) -> Result<(), StartError> {
        let (process, session) = &*state;

        tokio::select! {
            () = session.ready.notified() => {}
            exit = process.wait() => return Err(StartError::Exit(Self::exit_code(exit))),
            () = tokio::time::sleep(Connection::START_TIMEOUT) => {
                let _ = process.kill().await;

                return Err(StartError::Timeout);
            }
        }

        session.active.store(true, Ordering::SeqCst);

        if let Some(deliveries) = session.deliveries.take() {
            task::spawn_local(Self::forward(session.channel.clone(), deliveries));
        }

        task::spawn_local(Self::watch(Rc::clone(&state)));

        Ok(())
    }

    async fn forward(
        channel: ClientChannel<BridgePeer, BridgeDriver>,
        mut deliveries: mpsc::UnboundedReceiver<Delivery<BridgePeer, BridgeDriver>>,
    ) {
        while let Some(delivery) = deliveries.recv().await {
            delivery.send(&channel);
        }
    }

    /// Reports an exit that `Connection::stop` didn't cause.
    async fn watch(state: Rc<(Process<BridgeDriver>, Self)>) {
        let (process, session) = &*state;
        let exit = tokio::select! {
            exit = process.wait() => exit,
            _ = session.channel.close_event() => process.stop(Connection::STOP_TIMEOUT).await,
        };

        if session.active.swap(false, Ordering::SeqCst) {
            session.frames.clear();
            EVENTS.push(Event::Exit {
                code: Self::exit_code(exit),
            });
        }
    }

    fn exit_code(exit: io::Result<Exit>) -> Option<i32> {
        exit.ok()
            .and_then(|exit| exit.status)
            .and_then(|status| status.code())
    }

    fn receive(notification: BridgeNotification, frames: &FrameTable) {
        match notification {
            BridgeNotification::Ready(_) => {}
            BridgeNotification::Command(message) => EVENTS.push(Event::Command {
                view: message.view,
                name: message.name.into_owned(),
                argument: message.argument.into_owned(),
                is_trusted: message.is_trusted,
            }),
            BridgeNotification::Console(message) => EVENTS.push(Event::Console {
                view: message.view,
                level: message.level,
                message: message.message.into_owned(),
                source: message.source.into_owned(),
                line: message.line,
                column: message.column,
            }),
            BridgeNotification::Cursor(message) => EVENTS.push(Event::Cursor {
                view: message.view,
                cursor: message.cursor,
            }),
            BridgeNotification::Load(message) => EVENTS.push(Event::Load {
                view: message.view,
                stage: message.stage,
                url: message.url.into_owned(),
                failure: message.failure.map(|failure| LoadFailure {
                    code: failure.code,
                    description: failure.description,
                    domain: failure.domain,
                }),
            }),
            BridgeNotification::Log(message) => {
                EVENTS.log(message.level, message.message.into_owned())
            }
            BridgeNotification::Clipboard(message) => EVENTS.push(Event::Clipboard {
                view: message.view,
                operation: message.operation,
                text: message.text.into_owned(),
            }),
            BridgeNotification::Frame(message) => {
                frames.store(
                    message.view,
                    message.width,
                    message.height,
                    message.pixels.0,
                );
            }
        }
    }
}
