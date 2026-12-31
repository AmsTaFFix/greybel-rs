use std::process::ExitCode;

use clap::Args;
use duplex_provider_driver_worker::process::Worker;
use greybel_daemon_client::{NativeTransport, TaskReporter};

use crate::{Builder, SetupError};

#[derive(Debug, Args)]
pub struct BuilderProgram {}

impl BuilderProgram {
    pub fn run(self) -> ExitCode {
        Worker::new().serve(NativeTransport::create_roles(), |transport| {
            let reporter = TaskReporter::from_env(transport);
            let builder = Builder::new(transport)?;

            Ok::<_, SetupError>(async move {
                tokio::select! {
                    () = builder.serve() => {}
                    () = reporter.await_stop_request() => {}
                }

                Ok(())
            })
        })
    }
}
