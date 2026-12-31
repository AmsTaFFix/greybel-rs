use std::cell::RefCell;
use std::rc::Rc;

use crate::failure::TargetFailure;
use crate::report::DeployReport;
use crate::session::{DeployError, DeploySession};

pub trait DeployTarget {
    const DISPLAY_NAME: &str;

    /// Returns a script failure message, or `None` after successful completion.
    fn run(
        &self,
        script: &str,
        arguments: &[String],
        title: Option<&str>,
        input: &DeployInput,
        on_line: impl FnMut(&str),
    ) -> impl Future<Output = Result<Option<String>, TargetFailure>>;
}

#[derive(Debug, Clone)]
pub struct DeployInput(Rc<RefCell<InputState>>);

#[derive(Debug)]
struct InputState {
    session: DeploySession,
    failure: Option<DeployError>,
}

impl DeployInput {
    pub fn respond(&self, prompt: &str) -> Result<String, DeployError> {
        let mut state = self.0.borrow_mut();
        let response = state.session.respond(prompt);

        if let Err(error) = &response {
            state.failure.get_or_insert_with(|| error.clone());
        }

        response
    }

    pub(crate) fn new(session: DeploySession) -> Self {
        Self(Rc::new(RefCell::new(InputState {
            session,
            failure: None,
        })))
    }

    pub(crate) fn finish(self, message: Option<String>) -> Result<DeployReport, String> {
        let state = Rc::try_unwrap(self.0)
            .map_err(|_| "the deploy script still runs".to_owned())?
            .into_inner();

        if let Some(failure) = state.failure {
            return Err(failure.to_string());
        }

        if let Some(message) = message {
            return Err(message);
        }

        state
            .session
            .into_report()
            .map_err(|error| error.to_string())
    }
}
