mod error;
mod router;
mod state;
mod task;

use std::pin::pin;
use std::rc::Rc;

use duplex_channel::ChannelOptions;
use duplex_provider::Provider;
use duplex_transport::{Driver, Transport};
pub use error::SetupError;
use futures_util::future::select;
use router::BuilderHandler;
pub(crate) use state::BuilderState;
use task::{ResultResponder as _, Task};
use tokio::sync::mpsc::{self, UnboundedReceiver};

use crate::protocol::BuilderRouter as _;

pub struct Builder<D: Driver> {
    state: Rc<BuilderState<D>>,
    tasks: UnboundedReceiver<Task>,
}

impl<D: Driver> Builder<D> {
    pub fn new(transport: &Transport<D>) -> Result<Self, SetupError> {
        let (task_sender, tasks) = mpsc::unbounded_channel();
        let mut provider = Provider::new(transport, ChannelOptions::default());

        BuilderHandler { tasks: task_sender }.attach(&mut provider);

        Ok(Self {
            state: Rc::new(BuilderState::new(transport, provider)?),
            tasks,
        })
    }

    pub async fn serve(self) {
        let Self { state, mut tasks } = self;
        let close_event = pin!(state.builder.close_event());
        let builds = async {
            while let Some(task) = tasks.recv().await {
                match task {
                    Task::Build(build, responder) => {
                        responder.settle(
                            crate::BuildRun::new(&build, &*state)
                                .run(|resolution| state.provider(resolution))
                                .await,
                        );
                    }
                    Task::Import(import, responder) => {
                        responder.settle(
                            crate::ImportRun::new(&import, &*state)
                                .run(|resolution| state.provider(resolution))
                                .await,
                        );
                    }
                }
            }
        };

        select(pin!(builds), close_event).await;
    }
}
