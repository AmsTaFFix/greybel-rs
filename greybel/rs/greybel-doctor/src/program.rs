use std::io;
use std::process::ExitCode;

use clap::Args;
use duplex_provider_driver_worker::process::Worker;
use greybel_daemon_client::{NativeTransport, TaskReporter};

use crate::server::{DoctorServer, ServerOptions};

#[derive(Debug, Args)]
pub struct DoctorProgram {}

impl DoctorProgram {
    pub fn run(self, version: &str) -> ExitCode {
        let Some(program_folder) = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(ToOwned::to_owned))
        else {
            eprintln!("this program's folder is unknown");

            return ExitCode::FAILURE;
        };
        let options = ServerOptions {
            version: version.to_owned(),
            program_folder,
        };

        Worker::new().serve(NativeTransport::create_roles(), |transport| {
            let reporter = TaskReporter::from_env(transport);
            let server = DoctorServer::new(transport, options)?;

            Ok::<_, io::Error>(async move {
                tokio::select! {
                    () = server.serve() => {}
                    () = reporter.await_stop_request() => {}
                }

                Ok(())
            })
        })
    }
}
