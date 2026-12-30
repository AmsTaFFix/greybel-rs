#![cfg(target_family = "wasm")]

use std::cell::Cell;
use std::error::Error;

use duplex_provider_driver_worker::{ProviderWorker, WorkerBootstrap};
use duplex_transport::TransportOptions;
use greybel_api_reference::Documentation;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerBootstrap::report_panics();

    let scope = WorkerBootstrap::accept(|ports| {
        let transport = ports.claim_main(ProviderWorker, TransportOptions::default())?;

        Ok::<_, Box<dyn Error>>(Cell::new(Some(Documentation::new(&transport)?)))
    });

    wasm_bindgen_futures::spawn_local(async move {
        let scope = scope
            .await
            .unwrap_or_else(|error| panic!("the API reference can't start: {error}"));

        if let Some(documentation) = scope.handles().take() {
            documentation.serve().await;
        }
    });
}
