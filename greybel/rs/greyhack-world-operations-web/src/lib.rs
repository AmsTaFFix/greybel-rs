#![cfg(target_family = "wasm")]

mod message_queue;

use std::cell::Cell;
use std::error::Error;
use std::rc::Rc;

use duplex_client_driver_worker::ClientWorker;
use duplex_provider_driver_worker::{
    PostMessageDriver, ProviderWorker, WorkerBootstrap, WorkerScope,
};
use duplex_scheduler::WebScheduler;
use duplex_transport::{ClientProviderPair, Transport, TransportOptions};
use futures_util::StreamExt;
use greybel_daemon_client::{TaskReporter, WorkerLaunch};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_host::protocol::ResetFailure;
use greyhack_world_host::{ServeOptions, WorldGeneration, WorldHost, WorldSource};
use greyhack_world_operations::WorldServer;
use message_queue::MessageQueue;
use wasm_bindgen::prelude::wasm_bindgen;

type ConnectionDriver = PostMessageDriver<ClientProviderPair<ClientWorker, ProviderWorker>>;

struct Connection {
    transport: Transport<ConnectionDriver>,
    /// The first connection is the daemon's, which supervises this worker.
    reporter: Option<TaskReporter<ConnectionDriver>>,
}

struct MemoryWorldSource {
    seed: String,
}

impl MemoryWorldSource {
    async fn generate(&self) -> Result<WorldServer, String> {
        let world = World::from_seed(&self.seed, &PlayerOptions::default())
            .await
            .map_err(|error| error.to_string())?;

        WorldServer::new(world, Rc::new(WebScheduler))
            .await
            .map_err(|error| error.to_string())
    }
}

impl WorldSource for MemoryWorldSource {
    fn regenerate(&self) -> WorldGeneration<'_> {
        Box::pin(async move {
            self.generate()
                .await
                .map_err(|message| ResetFailure::Generation { message })
        })
    }
}

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerBootstrap::report_panics();

    let launch = WorkerLaunch::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let launch = launch.await;
        let messages = MessageQueue::listen();
        let options = ServeOptions::try_parse(&launch.arguments)
            .unwrap_or_else(|error| panic!("the world server's arguments are invalid: {error}"));
        let source = MemoryWorldSource { seed: options.seed };
        let world = source.generate().await.expect("the world generates");
        let host = WorldHost::new(
            source.seed.clone(),
            world,
            Box::new(source),
            WebScheduler,
            Box::new(|| {}),
        );
        let launch = Cell::new(Some(launch));
        let mut connections = WorkerBootstrap::listen(move |ports| {
            let transport = ports.claim_main(
                ClientProviderPair::new(ClientWorker, ProviderWorker),
                TransportOptions::default(),
            )?;

            host.attach(&transport)?;

            Ok::<_, Box<dyn Error>>(Connection {
                reporter: launch
                    .take()
                    .map(|launch| TaskReporter::from_launch(&launch, &transport)),
                transport,
            })
        });
        let mut scopes = Vec::new();

        messages.replay();

        while let Some(connection) = connections.next().await {
            let Ok(scope) = connection else { continue };

            if let Some(reporter) = &scope.handles().reporter {
                reporter.report_ready(None);
            }

            scopes.retain(|scope: &WorkerScope<Connection>| {
                scope.handles().transport.end_reason().is_none()
            });
            scopes.push(scope);
        }
    });
}
