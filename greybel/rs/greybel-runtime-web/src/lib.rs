#![cfg(target_family = "wasm")]

use std::cell::Cell;
use std::error::Error;
use std::rc::Rc;

use duplex_client_driver_worker::ClientWorker;
use duplex_core::Protocol as _;
use duplex_provider_driver_worker::{EventLoop, ProviderWorker, WorkerBootstrap};
use duplex_transport::{ClientProviderPair, TransportOptions};
use greybel_daemon_client::{TaskReporter, WorkerLaunch};
use greybel_runtime::Runtime;
use greyhack_terminal_text::Renderer;
use greyscript_intrinsics::ServerConnection;
use greyscript_intrinsics::protocol::World;
use wasm_bindgen::prelude::wasm_bindgen;

/// The runtime yields to the worker event loop to process host messages, including pause.
#[wasm_bindgen(start, private)]
fn serve() {
    WorkerBootstrap::report_panics();

    let launch = WorkerLaunch::accept();

    wasm_bindgen_futures::spawn_local(async move {
        let launch = launch.await;
        let scope = WorkerBootstrap::accept(move |ports| {
            let transport = ports.claim_main(
                ClientProviderPair::new(ClientWorker, ProviderWorker),
                TransportOptions::default(),
            )?;
            let reporter = TaskReporter::from_launch(&launch, &transport);
            let renderer = Renderer::new(&transport)?;
            let runtime = if ports.has_channel(World::CHANNEL_ID) {
                let world = ports.claim_channel(
                    World::CHANNEL_ID,
                    ClientWorker,
                    TransportOptions::default(),
                )?;

                Runtime::with_world(&transport, ServerConnection::open(&world)?)?
            } else {
                Runtime::new(&transport)?
            };

            Ok::<_, Box<dyn Error>>(Cell::new(Some((runtime, renderer, reporter))))
        })
        .await
        .unwrap_or_else(|error| panic!("the runtime can't start: {error}"));

        if let Some((runtime, renderer, _reporter)) = scope.handles().take() {
            wasm_bindgen_futures::spawn_local(renderer.serve());
            runtime
                .with_yielder(Rc::new(|| Box::pin(EventLoop::yield_now())))
                .serve()
                .await;
        }
    });
}
