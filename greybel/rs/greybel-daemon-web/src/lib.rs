//! The host posts `{ greybelLauncher: [program names] }` with the launcher port, then supplies client ports via
//! `WorkerHost.open`.

#![cfg(target_family = "wasm")]

use std::rc::Rc;

use duplex_provider_driver_worker::{ClaimError, WorkerBootstrap, WorkerScope};
use duplex_transport::{Transport, TransportOptions};
use futures_util::StreamExt as _;
use greybel_daemon_server::{Daemon, WebDaemon, WebDriver, WebTransport};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start, private)]
fn serve() {
    WorkerBootstrap::report_panics();

    let platform = WebDaemon::accept(env!("CARGO_PKG_VERSION"));

    wasm_bindgen_futures::spawn_local(async move {
        let daemon = Daemon::new(platform.await, None);
        // The launcher port's message resumes this future before the worker receives the next message.
        let mut connections = WorkerBootstrap::listen({
            let daemon = Rc::clone(&daemon);

            move |ports| {
                let transport =
                    ports.claim_main(WebTransport::create_roles(), TransportOptions::default())?;

                daemon.attach(&transport);

                Ok::<_, ClaimError>(transport)
            }
        });

        wasm_bindgen_futures::spawn_local(async move {
            let mut scopes = Vec::new();

            while let Some(connection) = connections.next().await {
                let Ok(scope) = connection else { continue };

                scopes.retain(|scope: &WorkerScope<Transport<WebDriver>>| {
                    scope.handles().end_reason().is_none()
                });
                scopes.push(scope);
            }
        });

        daemon.run().await;
    });
}
