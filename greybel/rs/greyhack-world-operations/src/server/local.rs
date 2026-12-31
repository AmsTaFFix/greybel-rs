use duplex_client_driver_worker::{ClientWorker, MemoryDriver, MemoryPair};
use duplex_provider_driver_worker::ProviderWorker;
use duplex_scheduler::Scheduler;
use duplex_transport::{Transport, TransportOptions};

use super::WorldServer;

impl WorldServer {
    #[must_use]
    pub fn connect<S: Scheduler>(&self, scheduler: S) -> Transport<MemoryDriver<S, ClientWorker>> {
        let (program, server) = MemoryPair::new(scheduler, ClientWorker, ProviderWorker)
            .prepare(TransportOptions::default(), TransportOptions::default());

        self.attach(server.transport())
            .expect("a new transport has no other game server");
        server.start().expect("the server end starts");

        program.start().expect("the program end starts")
    }

    #[cfg(not(target_family = "wasm"))]
    #[must_use]
    pub fn connect_on_tokio(
        &self,
    ) -> Transport<MemoryDriver<duplex_scheduler::TokioScheduler, ClientWorker>> {
        self.connect(duplex_scheduler::TokioScheduler::new())
    }
}
