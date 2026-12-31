use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::rc::Rc;

use duplex_channel::{ChannelOptions, NextMessage, NextNotification, Responder};
use duplex_client::{Client, ClientChannel};
use duplex_transport::{Driver, Transport};
use futures_channel::oneshot;
use greybel_daemon_server::TASK_VARIABLE;
use greybel_daemon_server::protocol::program::{
    Log, Output, Program, ProgramRouter, Progress, Ready, Release, Retain, State, Stop,
};
#[cfg(not(target_family = "wasm"))]
use greybel_daemon_server::{NativeDriver, NativeTransport};

pub struct TaskReporter<D: Driver> {
    channel: Option<ClientChannel<Program, D>>,
    stop: Rc<RefCell<Option<oneshot::Receiver<()>>>>,
    retention: Rc<Retention>,
}

#[derive(Default)]
struct Retention {
    count: Cell<u32>,
    is_stopping: Cell<bool>,
    listeners: RefCell<Vec<Box<dyn Fn()>>>,
}

impl Retention {
    fn retain(&self) -> bool {
        if self.is_stopping.get() {
            return false;
        }

        self.count.set(self.count.get() + 1);
        self.notify();

        true
    }

    fn release(&self) {
        self.count.set(self.count.get().saturating_sub(1));
        self.notify();
    }

    fn notify(&self) {
        for listener in self.listeners.borrow().iter() {
            listener();
        }
    }
}

/// Stop requests come from the daemon's `Stop` or connection loss; a task cannot run without its supervisor.
#[derive(Clone)]
struct StopSignal(Rc<RefCell<Option<oneshot::Sender<()>>>>);

impl StopSignal {
    fn send(&self) {
        if let Some(stop) = self.0.borrow_mut().take() {
            let _ = stop.send(());
        }
    }
}

struct ProgramHandler {
    stop: StopSignal,
    retention: Rc<Retention>,
}

impl ProgramRouter for ProgramHandler {
    fn handle_stop(&self, _message: Stop, _next: NextNotification<Stop>) {
        self.stop.send();
    }

    fn handle_retain(
        &self,
        _message: Retain,
        responder: Responder<bool, Infallible>,
        _next: NextMessage<Retain>,
    ) {
        responder.respond(self.retention.retain());
    }

    fn handle_release(&self, _message: Release, _next: NextNotification<Release>) {
        self.retention.release();
    }
}

impl<D: Driver> TaskReporter<D> {
    #[must_use]
    pub fn from_env(transport: &Transport<D>) -> Self {
        if Self::has_supervisor() {
            Self::open(transport)
        } else {
            Self::without_daemon()
        }
    }

    #[must_use]
    pub fn has_supervisor() -> bool {
        std::env::var_os(TASK_VARIABLE).is_some()
    }

    #[cfg(feature = "web")]
    #[must_use]
    pub fn from_launch(launch: &crate::WorkerLaunch, transport: &Transport<D>) -> Self {
        if launch.task.is_some() {
            Self::open(transport)
        } else {
            Self::without_daemon()
        }
    }

    #[must_use]
    pub fn open(transport: &Transport<D>) -> Self {
        let (sender, stop) = oneshot::channel();
        let signal = StopSignal(Rc::new(RefCell::new(Some(sender))));
        let retention = Rc::new(Retention::default());
        let mut client = Client::<Program, _>::new(transport, ChannelOptions::default());

        ProgramHandler {
            stop: signal.clone(),
            retention: Rc::clone(&retention),
        }
        .attach(&mut client);
        client.subscribe_close(move |_| signal.send());

        Self {
            channel: client.connect().ok(),
            stop: Rc::new(RefCell::new(Some(stop))),
            retention,
        }
    }

    #[must_use]
    pub fn without_daemon() -> Self {
        Self {
            channel: None,
            stop: Rc::new(RefCell::new(None)),
            retention: Rc::new(Retention::default()),
        }
    }

    #[must_use]
    pub fn is_retained(&self) -> bool {
        self.retention.count.get() > 0
    }

    pub fn stop_unless_active(&self) -> bool {
        if self.is_retained() {
            return false;
        }

        self.retention.is_stopping.set(true);

        true
    }

    pub fn subscribe_retention(&self, listener: impl Fn() + 'static) {
        self.retention
            .listeners
            .borrow_mut()
            .push(Box::new(listener));
    }

    #[must_use]
    pub const fn has_channel(&self) -> bool {
        self.channel.is_some()
    }

    pub fn report_progress(&self, text: &str, items: Option<(u64, u64)>) {
        self.send(&Progress {
            text: text.into(),
            current: items.map(|(current, _)| current),
            total: items.map(|(_, total)| total),
        });
    }

    pub fn report_state(&self, text: &str) {
        self.send(&State { text: text.into() });
    }

    pub fn report_output(&self, text: &str) {
        self.send(&Output { text: text.into() });
    }

    pub fn report_log(&self, text: &str) {
        self.send(&Log { text: text.into() });
    }

    pub fn report_ready(&self, endpoint: Option<&str>) {
        self.send(&Ready {
            endpoint: endpoint.map(Into::into),
        });
    }

    pub async fn await_stop_request(&self) {
        let stop = self.stop.borrow_mut().take();

        let has_stop_request = match stop {
            Some(stop) => stop.await.is_ok(),
            None => false,
        };

        if !has_stop_request {
            std::future::pending::<()>().await;
        }
    }

    fn send<M>(&self, message: &M)
    where
        M: duplex_core::Message<Sender = Program>
            + duplex_channel::OutboundMessage<typecast_binary::Binary>,
    {
        if let Some(channel) = &self.channel {
            let _ = channel.send(message);
        }
    }
}

#[cfg(not(target_family = "wasm"))]
impl TaskReporter<NativeDriver> {
    /// For a program whose standard streams carry only the task protocol.
    pub fn from_stdio() -> Result<Self, duplex_transport::StartError> {
        let transport = NativeTransport::prepare_stdio();
        let reporter = Self::from_env(transport.transport());

        transport.start()?;

        Ok(reporter)
    }
}

#[cfg(test)]
#[path = "tests/reporter.rs"]
mod tests;
