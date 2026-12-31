use std::process::ExitCode;
use std::time::Duration;

use clap::Args;
use greybel_daemon_client::{NativeDriver, TaskReporter};
use tokio::task::LocalSet;

use crate::{ServeError, WatchServer};

#[derive(Debug, Args)]
pub struct GameWatchProgram {
    /// The port of the message hook to watch.
    #[arg(long)]
    port: u16,
    /// Stops this many seconds after the last client disconnects; 0 stops immediately.
    #[arg(long, value_name = "SECONDS", default_value_t = 30)]
    idle_timeout: u64,
}

impl GameWatchProgram {
    pub fn run(self) -> ExitCode {
        if !TaskReporter::<NativeDriver>::has_supervisor() {
            eprintln!("the game watch serves only as a service of the Greybel daemon");

            return ExitCode::FAILURE;
        }

        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("{error}");

                return ExitCode::FAILURE;
            }
        };
        let result = LocalSet::new().block_on(&runtime, async {
            let server =
                WatchServer::bind(self.port, Duration::from_secs(self.idle_timeout)).await?;
            let reporter = TaskReporter::from_stdio().map_err(ServeError::Supervision)?;

            reporter.report_ready(Some(&server.endpoint()?));
            server.serve(Some(&reporter)).await;

            Ok::<(), ServeError>(())
        });

        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }
}
