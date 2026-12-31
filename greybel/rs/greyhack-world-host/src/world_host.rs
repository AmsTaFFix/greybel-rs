use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::{Rc, Weak};

use duplex_channel::{ChannelOptions, ConnectionEnd, NextMessage, Responder};
use duplex_core::ErrorCode;
use duplex_provider::{ListenError, PendingConnection, Provider};
use duplex_scheduler::Scheduler;
use duplex_transport::{Driver, Transport};
use greyhack_world_operations::WorldServer;

use crate::protocol::{self, Host, HostInfo, HostRouter, Reset, ResetFailure};

pub type WorldGeneration<'a> =
    Pin<Box<dyn Future<Output = Result<WorldServer, ResetFailure>> + 'a>>;

pub trait WorldSource {
    fn regenerate(&self) -> WorldGeneration<'_>;

    fn finish_reset(&self) {}
}

struct ConnectionEntry {
    close_world: Rc<dyn Fn()>,
    /// Dropping the last handle of a channel closes it.
    _admin: Box<dyn Any>,
}

pub struct WorldHost<S: Scheduler> {
    seed: String,
    scheduler: S,
    world: RefCell<WorldServer>,
    source: Box<dyn WorldSource>,
    channels: RefCell<HashMap<u64, ConnectionEntry>>,
    next_connection_id: Cell<u64>,
    on_activity: Box<dyn Fn()>,
}

impl<S: Scheduler> WorldHost<S> {
    #[must_use]
    pub fn new(
        seed: impl Into<String>,
        world: WorldServer,
        source: Box<dyn WorldSource>,
        scheduler: S,
        on_activity: Box<dyn Fn()>,
    ) -> Rc<Self> {
        Rc::new(Self {
            seed: seed.into(),
            scheduler,
            world: RefCell::new(world),
            source,
            channels: RefCell::default(),
            next_connection_id: Cell::new(0),
            on_activity,
        })
    }

    #[must_use]
    pub fn seed(&self) -> &str {
        &self.seed
    }

    #[must_use]
    pub fn world(&self) -> WorldServer {
        self.world.borrow().clone()
    }

    #[must_use]
    pub fn connection_count(&self) -> usize {
        self.channels.borrow().len()
    }

    pub fn attach<D: Driver>(self: &Rc<Self>, transport: &Transport<D>) -> Result<(), ListenError> {
        let id = self.next_connection_id.get();
        let closes = Rc::new(Cell::new(0));
        let end = {
            let host = Rc::downgrade(self);

            move |_: &ConnectionEnd| {
                closes.set(closes.get() + 1);

                if closes.get() == 2
                    && let Some(host) = host.upgrade()
                {
                    let entry = host.channels.borrow_mut().remove(&id);

                    drop(entry);
                    (host.on_activity)();
                }
            }
        };
        let world = self.world.borrow().attach(transport)?;
        let mut provider = Provider::<Host, _>::new(transport, ChannelOptions::default());

        self.next_connection_id.set(id + 1);
        world.subscribe_close(end.clone());
        provider.subscribe_close(end);
        HostHandler(Rc::downgrade(self)).attach(&mut provider);

        let admin = provider.listen()?;

        self.channels.borrow_mut().insert(
            id,
            ConnectionEntry {
                close_world: Rc::new(move || world.close(ErrorCode::ClosedChannel)),
                _admin: Box::new(admin),
            },
        );
        (self.on_activity)();

        Ok(())
    }

    async fn reset(&self) -> Result<HostInfo, ResetFailure> {
        let world = self.source.regenerate().await?;
        let previous = std::mem::replace(&mut *self.world.borrow_mut(), world);

        let channels: Vec<_> = self
            .channels
            .borrow()
            .values()
            .map(|channel| Rc::clone(&channel.close_world))
            .collect();

        for close_world in channels {
            close_world();
        }

        drop(previous);
        self.source.finish_reset();

        Ok(HostInfo {
            seed: self.seed.clone(),
        })
    }
}

struct HostHandler<S: Scheduler>(Weak<WorldHost<S>>);

impl<S: Scheduler> HostRouter for HostHandler<S> {
    fn handle_connect(&self, (): (), connection: PendingConnection<protocol::WorldHost>) {
        if let Some(host) = self.0.upgrade() {
            connection.accept(HostInfo {
                seed: host.seed.clone(),
            });
        }
    }

    fn handle_reset(
        &self,
        _message: Reset,
        responder: Responder<HostInfo, ResetFailure>,
        _next: NextMessage<Reset>,
    ) {
        let Some(host) = self.0.upgrade() else {
            return;
        };

        host.scheduler.clone().spawn(Box::pin(async move {
            match host.reset().await {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }));
    }
}
