use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

use duplex_channel::{Channel, OutboundMessage};
use duplex_core::Message;
use typecast_binary::Binary;

use crate::protocol::renderer::{Log, LogLevel, Renderer};
use crate::protocol::{Delivery, RendererDriver};

/// Messages from Ultralight's callbacks, sent after the renderer handles a message or renders. Ultralight also calls
/// its logger from its own threads.
pub struct Outbox;

static DELIVERIES: Mutex<VecDeque<Delivery<Renderer, RendererDriver>>> =
    Mutex::new(VecDeque::new());

impl Outbox {
    pub fn push<M>(message: M)
    where
        M: OutboundMessage<Binary> + Message<Sender = Renderer> + Send + 'static,
    {
        Self::lock().push_back(Delivery::new(message));
    }

    pub fn log(level: LogLevel, message: impl Into<String>) {
        Self::push(Log {
            level,
            message: message.into().into(),
        });
    }

    pub fn flush(channel: &Channel<Renderer, RendererDriver>) -> bool {
        let deliveries = std::mem::take(&mut *Self::lock());

        deliveries
            .into_iter()
            .all(|delivery| delivery.send(channel))
    }

    fn lock() -> MutexGuard<'static, VecDeque<Delivery<Renderer, RendererDriver>>> {
        DELIVERIES.lock().unwrap_or_else(|error| error.into_inner())
    }
}
