use std::io;
use std::process::ExitCode;

use clap::{Args, Subcommand};
use duplex_provider_driver_worker::process::Worker;
use greybel_daemon_client::{NativeDriver, NativeTransport, TaskReporter};
use tokio::task::LocalSet;

use crate::store::{WorldStore, WorldStoreServer};
use crate::{LoopbackWorldServer, ServeOptions};

#[derive(Debug, Args)]
pub struct WorldServerProgram {
    #[command(flatten)]
    options: ServeOptions,
    #[command(subcommand)]
    action: Option<WorldAction>,
}

#[derive(Debug, Subcommand)]
enum WorldAction {
    /// Lists and deletes the saved worlds of the worlds folder through the world-store protocol, as a task of the
    /// daemon.
    Store,
}

impl WorldServerProgram {
    pub fn run(self) -> ExitCode {
        match self.action {
            Some(WorldAction::Store) => Self::serve_store(&self.options),
            None => Self::serve(self.options),
        }
    }

    fn serve(options: ServeOptions) -> ExitCode {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())
            .and_then(|runtime| {
                LocalSet::new()
                    .block_on(&runtime, LoopbackWorldServer::serve(options))
                    .map_err(|error| error.to_string())
            });

        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }

    fn serve_store(options: &ServeOptions) -> ExitCode {
        if !TaskReporter::<NativeDriver>::has_supervisor() {
            eprintln!("the store serves only as a task of the daemon");

            return ExitCode::FAILURE;
        }

        let Some(folder) = options
            .worlds
            .clone()
            .or_else(WorldStore::resolve_default_folder)
        else {
            eprintln!("no worlds folder is known; pass --worlds");

            return ExitCode::FAILURE;
        };

        Worker::new().serve(NativeTransport::create_roles(), |transport| {
            let reporter = TaskReporter::from_env(transport);
            let server = WorldStoreServer::new(transport, folder)?;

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
