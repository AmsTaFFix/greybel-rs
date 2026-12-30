use std::process::ExitCode;

use duplex_provider::ListenError;
use duplex_provider_driver_worker::process::{ProviderProcess, Worker};
use greyhack_terminal_text::Renderer;

fn main() -> ExitCode {
    Worker::new().serve(ProviderProcess, |transport| {
        let renderer = Renderer::new(transport)?;

        Ok::<_, ListenError>(async move {
            renderer.serve().await;

            Ok(())
        })
    })
}
