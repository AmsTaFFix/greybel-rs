use duplex_channel::{Channel, OutboundMessage};
use duplex_client_driver_stream::StreamDriver;
use duplex_client_driver_worker::process::ClientProcess;
use duplex_core::{Message, Peer};
use duplex_provider_driver_worker::process::ProviderProcess;
use duplex_transport::Driver;
use typecast_binary::Binary;

pub mod bridge {
    pub use crate::bindings::browser_client::*;
}

pub mod renderer {
    pub use crate::bindings::browser_provider::*;
}

pub type BridgeDriver = StreamDriver<ClientProcess>;
pub type RendererDriver = StreamDriver<ProviderProcess>;

type ChannelSend<P, D> = dyn FnOnce(&Channel<P, D>) -> bool + Send;

/// A message of peer `P`, queued for the thread that owns the channel.
pub struct Delivery<P: Peer, D: Driver>(Box<ChannelSend<P, D>>);

impl<P: Peer, D: Driver> Delivery<P, D> {
    pub fn new<M>(message: M) -> Self
    where
        M: OutboundMessage<Binary> + Message<Sender = P> + Send + 'static,
    {
        Self(Box::new(move |channel| channel.send(&message).is_ok()))
    }

    pub fn send(self, channel: &Channel<P, D>) -> bool {
        (self.0)(channel)
    }
}
