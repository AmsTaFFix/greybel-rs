use std::process::ExitCode;
use std::rc::Rc;

use clap::Args;
use duplex_provider::ListenError;
use duplex_provider_driver_worker::process::Worker;
use duplex_scheduler::TokioScheduler;
use duplex_transport::Transport;
use greybel_daemon_client::{NativeDriver, NativeTransport, TaskReporter};

use crate::{EditorHost, Runtime, WorldFactory, connect_over_tcp};

#[derive(Debug, Args)]
pub struct RuntimeProgram {
    /// Endpoint of the world server to run programs in.
    #[arg(long, value_name = "ENDPOINT")]
    world: Option<String>,
}

type TransportAttachment = Box<dyn FnOnce(&Transport<NativeDriver>) -> Result<(), ListenError>>;

#[derive(Default)]
pub struct RuntimeServiceContainer {
    attach: Option<TransportAttachment>,
    worlds: Option<Rc<dyn WorldFactory<TokioScheduler>>>,
}

impl RuntimeServiceContainer {
    #[must_use]
    pub fn with_attachment(
        mut self,
        attach: impl FnOnce(&Transport<NativeDriver>) -> Result<(), ListenError> + 'static,
    ) -> Self {
        self.attach = Some(Box::new(attach));

        self
    }

    #[must_use]
    pub fn with_worlds(mut self, worlds: Rc<dyn WorldFactory<TokioScheduler>>) -> Self {
        self.worlds = Some(worlds);

        self
    }
}

impl RuntimeProgram {
    pub fn run(self, services: RuntimeServiceContainer) -> ExitCode {
        Worker::new().serve(NativeTransport::create_roles(), |transport| {
            let reporter = TaskReporter::from_env(transport);
            let runtime = self.create_runtime(services, transport)?;

            Ok::<_, String>(async move {
                tokio::select! {
                    () = runtime.serve() => {}
                    () = reporter.await_stop_request() => {}
                }

                Ok(())
            })
        })
    }

    fn create_runtime(
        self,
        services: RuntimeServiceContainer,
        transport: &Transport<NativeDriver>,
    ) -> Result<Runtime<EditorHost<NativeDriver>>, String> {
        if let Some(attach) = services.attach {
            attach(transport).map_err(|error| error.to_string())?;
        }

        match (self.world, services.worlds) {
            (Some(endpoint), _) => {
                let world = connect_over_tcp(&endpoint).map_err(|error| {
                    format!("the world server at {endpoint} is unreachable: {error}")
                })?;

                Runtime::with_world(transport, world)
            }
            (None, Some(worlds)) => Runtime::with_world_factory(transport, worlds),
            (None, None) => Runtime::new(transport),
        }
        .map_err(|error| error.to_string())
    }
}
