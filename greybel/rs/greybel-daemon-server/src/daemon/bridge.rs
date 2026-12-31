use std::cell::RefCell;

use duplex_core::Role;
use duplex_local_messaging::{Port, PortReceiver, PortSender};
use duplex_relay::{Relay, RelayError};
use duplex_scheduler::Scheduler as _;
use duplex_transport::{Driver, Transport};
use futures_channel::oneshot;
use futures_util::future::{AbortHandle, Abortable, select};

use crate::protocol::server::{ChannelRole, RelayChannel};

/// Each channel's relays swap roles across the two transports. Releasing the controller drops the joined ports, so
/// the program's channel listens or opens again for the next controller.
pub(super) struct ChannelBridge<D: Driver> {
    program: Transport<D>,
    channels: Vec<(u32, Role)>,
    joins: RefCell<Vec<AbortHandle>>,
    relay_ends: RefCell<Vec<oneshot::Receiver<()>>>,
}

impl<D: Driver> ChannelBridge<D> {
    pub(super) fn new(program: Transport<D>, relays: &[RelayChannel]) -> Self {
        Self {
            program,
            channels: relays
                .iter()
                .map(|relay| (relay.channel, Self::to_role(relay.program_role)))
                .collect(),
            joins: RefCell::default(),
            relay_ends: RefCell::default(),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// The previous controller's relays must end before its channels can be reused.
    pub(super) async fn attach(
        &self,
        controller: &Transport<D>,
        scheduler: &D::Scheduler,
    ) -> Result<(), RelayError> {
        self.release();

        let relay_ends = self.relay_ends.take();

        for relay_end in relay_ends {
            let _ = relay_end.await;
        }

        self.connect(controller, scheduler)
    }

    pub(super) fn connect(
        &self,
        controller: &Transport<D>,
        scheduler: &D::Scheduler,
    ) -> Result<(), RelayError> {
        let mut joins = Vec::with_capacity(self.channels.len());

        for &(channel, program_role) in &self.channels {
            match self.connect_channel(channel, program_role, controller, scheduler) {
                Ok(join) => joins.push(join),
                Err(error) => {
                    Self::abort(joins);

                    return Err(error);
                }
            }
        }

        self.joins.borrow_mut().extend(joins);

        Ok(())
    }

    pub(super) fn release(&self) {
        Self::abort(self.joins.take());
    }

    pub(super) const fn describe_error(error: RelayError) -> &'static str {
        match error {
            RelayError::Disconnected(_) => "the connection closed",
            RelayError::DuplicateEndpoint => "the connection already relays one of the channels",
            RelayError::UntrackedDriver
            | RelayError::UnsupportedRole
            | RelayError::MissingCapabilities
            | RelayError::Insecure => "the connection can't relay the channels",
        }
    }

    fn connect_channel(
        &self,
        channel: u32,
        program_role: Role,
        controller: &Transport<D>,
        scheduler: &D::Scheduler,
    ) -> Result<AbortHandle, RelayError> {
        let (program_relay, program_port) =
            Self::open_relay(&self.program, channel, Self::invert_role(program_role))?;
        let (controller_relay, controller_port) =
            Self::open_relay(controller, channel, program_role)?;
        let (join, registration) = AbortHandle::new_pair();

        for relay in [program_relay, controller_relay] {
            let (end_sender, relay_end) = oneshot::channel();

            self.relay_ends.borrow_mut().push(relay_end);
            scheduler.spawn(Box::pin(async move {
                relay.await;

                let _ = end_sender.send(());
            }));
        }

        scheduler.spawn(Box::pin(async move {
            let _ = Abortable::new(Self::join(program_port, controller_port), registration).await;
        }));

        Ok(join)
    }

    fn open_relay(
        transport: &Transport<D>,
        channel: u32,
        role: Role,
    ) -> Result<(Relay<D>, Port), RelayError> {
        let mut relay_port = None;
        let relay = Relay::try_spawn_channel(transport, channel, role, |port| {
            relay_port = Some(port);
        })?;

        Ok((relay, relay_port.expect("a new relay passes its port")))
    }

    async fn join(first: Port, second: Port) {
        let (first_sender, first_receiver) = first.split();
        let (second_sender, second_receiver) = second.split();

        select(
            Box::pin(Self::forward(first_receiver, second_sender)),
            Box::pin(Self::forward(second_receiver, first_sender)),
        )
        .await;
    }

    /// Acknowledges a batch only after the other side took it, so a slow reader also slows the sender.
    async fn forward(mut receiver: PortReceiver, mut sender: PortSender) {
        while let Some(batch) = receiver.take_pending().await {
            if sender.send(batch.bytes()).await.is_err() || sender.flush().await.is_err() {
                break;
            }

            batch.acknowledge();
        }
    }

    fn abort(joins: Vec<AbortHandle>) {
        for join in joins {
            join.abort();
        }
    }

    pub(super) const fn to_role(role: ChannelRole) -> Role {
        match role {
            ChannelRole::Client => Role::Client,
            ChannelRole::Provider => Role::Provider,
        }
    }

    const fn invert_role(role: Role) -> Role {
        match role {
            Role::Client => Role::Provider,
            Role::Provider => Role::Client,
        }
    }
}
