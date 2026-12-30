use duplex_channel::Responder;

use crate::protocol::{Build, BuildFailure, BuildResult, Import};

pub(super) enum Task {
    Build(Box<Build<'static>>, Responder<BuildResult, BuildFailure>),
    Import(Import<'static>, Responder<u32, BuildFailure>),
}

pub(super) trait ResultResponder<R, F> {
    fn settle(self, result: Result<R, F>);
}

impl<R: 'static, F: 'static> ResultResponder<R, F> for Responder<R, F> {
    fn settle(self, result: Result<R, F>) {
        match result {
            Ok(response) => self.respond(response),
            Err(failure) => self.fail(failure),
        }
    }
}
