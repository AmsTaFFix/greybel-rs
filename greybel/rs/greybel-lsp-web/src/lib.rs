#![cfg(target_family = "wasm")]

mod language_server;
pub mod protocol;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod language_server_provider;
}

use std::cell::Cell;
use std::error::Error;

use duplex_provider_driver_worker::{ProviderWorker, WorkerBootstrap};
use duplex_transport::TransportOptions;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::language_server::LanguageServer;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerBootstrap::report_panics();

    let scope = WorkerBootstrap::accept(|ports| {
        let transport = ports.claim_main(ProviderWorker, TransportOptions::default())?;

        let server = LanguageServer::new(&transport)?;

        Ok::<_, Box<dyn Error>>(Cell::new(Some((server, transport))))
    });

    wasm_bindgen_futures::spawn_local(async move {
        let scope = scope
            .await
            .unwrap_or_else(|error| panic!("the language server can't start: {error}"));

        if let Some((server, transport)) = scope.handles().take() {
            server.serve().await;

            // Dropping the scope discards a close message that isn't sent yet.
            let _ = transport.drain().await;
        }
    });
}
