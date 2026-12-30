use std::process::ExitCode;

use duplex_provider_driver_worker::process::Worker;
use greybel_builder::{Builder, SetupError};
use greybel_daemon_server::NativeTransport;

fn main() -> ExitCode {
    Worker::new().serve(NativeTransport::create_roles(), |transport| {
        let builder = Builder::new(transport)?;

        Ok::<_, SetupError>(async move {
            builder.serve().await;

            Ok(())
        })
    })
}
