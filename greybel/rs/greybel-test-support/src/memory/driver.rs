use duplex_channel::ChannelOptions;
use duplex_client::{Client, ClientChannel, ClientCodec};
use duplex_core::{Capabilities, ClientSide, Peer, Protocol, ProviderSide, Role};
use duplex_provider::{Provider, ProviderChannel, ProviderCodec};
use duplex_transport::{CompletionMode, Driver, StartError, Submission, Transport, WeakTransport};
use typecast_binary::Binary;
use typecast_stream::OutboundRecord;

use super::{ManualScheduler, MemoryQueue};

/// Connects a client and a provider in one process through a queue that a test delivers.
pub struct Memory {
    pub(super) queue: MemoryQueue,
    pub(super) destination: Role,
}

impl Memory {
    #[must_use]
    pub fn create_transports() -> (Transport<Self>, Transport<Self>, MemoryQueue) {
        let queue = MemoryQueue::default();
        let client = queue.create_transport(Role::Client);
        let provider = queue.create_transport(Role::Provider);

        (client, provider, queue)
    }

    #[must_use]
    pub fn create_channel_pair<ClientPeer, ProviderPeer>() -> (
        ClientChannel<ClientPeer, Self>,
        ProviderChannel<ProviderPeer, Self>,
        MemoryQueue,
    )
    where
        ClientPeer: Peer<Side = ClientSide>,
        ProviderPeer: Peer<Side = ProviderSide>,
        ClientPeer::Protocol: ClientCodec<Binary> + Protocol<Open = ()>,
        ProviderPeer::Protocol: ProviderCodec<Binary>,
    {
        let (client_transport, provider_transport, queue) = Self::create_transports();
        let client = Client::new(&client_transport, ChannelOptions::default())
            .connect()
            .expect("the client connects");
        let provider = Provider::new(&provider_transport, ChannelOptions::default())
            .listen()
            .expect("the provider listens");

        queue.deliver();

        (client, provider, queue)
    }
}

impl Driver for Memory {
    type Scheduler = ManualScheduler;

    const CAPABILITIES: Capabilities = Capabilities::DUPLEX;
    const COMPLETION: CompletionMode = CompletionMode::Tracked;

    fn start(&self, _transport: WeakTransport<Self>) -> Result<(), StartError> {
        Ok(())
    }

    fn transport_name(&self) -> &'static str {
        "memory"
    }

    fn submit(&self, batch: OutboundRecord, _sequence: u64) -> Submission {
        self.queue.push(self.destination, batch.as_slice());

        Submission::Complete
    }

    fn scheduler(&self) -> &ManualScheduler {
        self.queue.scheduler()
    }

    fn random_bytes(&self) -> [u8; 16] {
        [0; 16]
    }
}
