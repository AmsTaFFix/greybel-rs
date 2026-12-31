use std::cell::Cell;
use std::error::Error;

use duplex_core::Protocol as _;
use duplex_provider_driver_worker::{ProviderWorker, WorkerBootstrap};
use duplex_transport::TransportOptions;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::protocol::io::Io;
use crate::service::TerminalService;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerBootstrap::report_panics();

    let scope = WorkerBootstrap::accept(|ports| {
        let view = ports.claim_main(ProviderWorker, TransportOptions::default())?;
        let page = if ports.has_channel(Io::CHANNEL_ID) {
            ports.claim_channel(Io::CHANNEL_ID, ProviderWorker, TransportOptions::default())?
        } else {
            view.clone()
        };

        Ok::<_, Box<dyn Error>>(Cell::new(Some(TerminalService::new(&view, &page)?)))
    });

    wasm_bindgen_futures::spawn_local(async move {
        let scope = scope
            .await
            .unwrap_or_else(|error| panic!("the terminal can't start: {error}"));

        if let Some(service) = scope.handles().take() {
            service.serve().await;
        }
    });
}
