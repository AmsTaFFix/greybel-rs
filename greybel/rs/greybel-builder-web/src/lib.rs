#![cfg(target_family = "wasm")]

use std::cell::Cell;
use std::error::Error;

use duplex_client_driver_worker::ClientWorker;
use duplex_provider_driver_worker::{ProviderWorker, WorkerBootstrap};
use duplex_transport::{ClientProviderPair, TransportOptions};
use greybel_builder::Builder;
use greybel_daemon_client::{TaskReporter, WorkerLaunch};
use wasm_bindgen::prelude::wasm_bindgen;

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
            let builder = Builder::new(&transport)?;

            Ok::<_, Box<dyn Error>>(Cell::new(Some((builder, reporter))))
        })
        .await
        .unwrap_or_else(|error| panic!("the builder can't start: {error}"));

        if let Some((builder, _reporter)) = scope.handles().take() {
            builder.serve().await;
        }
    });
}
