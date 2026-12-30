use duplex_channel::{NextMessage, Responder};
use tokio::sync::mpsc::UnboundedSender;

use super::task::{ResultResponder as _, Task};
use crate::protocol::{Build, BuildFailure, BuildResult, BuilderRouter, Import, Transform};

pub(super) struct BuilderHandler {
    pub(super) tasks: UnboundedSender<Task>,
}

impl BuilderHandler {
    fn queue(&self, task: Task) {
        let _ = self.tasks.send(task);
    }
}

impl BuilderRouter for BuilderHandler {
    fn handle_build(
        &self,
        message: Build<'static>,
        responder: Responder<BuildResult, BuildFailure>,
        _next: NextMessage<Build<'static>>,
    ) {
        self.queue(Task::Build(Box::new(message), responder));
    }

    fn handle_import(
        &self,
        message: Import<'static>,
        responder: Responder<u32, BuildFailure>,
        _next: NextMessage<Import<'static>>,
    ) {
        self.queue(Task::Import(message, responder));
    }

    fn handle_transform(
        &self,
        message: Transform<'static>,
        responder: Responder<String, BuildFailure>,
        _next: NextMessage<Transform<'static>>,
    ) {
        responder.settle(message.run());
    }
}
