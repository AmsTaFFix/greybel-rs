use std::future::Future;
use std::rc::Rc;

use greybel_terminal_extension::TerminalSize;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

use super::command::{Command, Reply};
use super::host::Host;
use super::state::RuntimeState;
use crate::protocol::{
    Breakpoint, Evaluation, EvaluationFailure, Exit, GameCaptureFailure, GameImage,
    InspectionFailure, Launch, LaunchFailure, Scope, SourceBreakpoint, StackFrame, StepMode,
    Variable,
};
use crate::uri::EditorUri as _;

pub struct Controller<H: Host> {
    state: Rc<RuntimeState<H>>,
    commands: UnboundedSender<Command>,
}

impl<H: Host> Clone for Controller<H> {
    fn clone(&self) -> Self {
        Self {
            state: Rc::clone(&self.state),
            commands: self.commands.clone(),
        }
    }
}

impl<H: Host> Controller<H> {
    pub(super) fn new(state: Rc<RuntimeState<H>>, commands: UnboundedSender<Command>) -> Self {
        Self { state, commands }
    }

    pub fn launch(
        &self,
        launch: Launch<'static>,
    ) -> impl Future<Output = Result<Exit, LaunchFailure>> + 'static {
        let result = self.request(|reply| Command::Launch(Box::new(launch), reply));

        async move { result.await.unwrap_or(Ok(Exit::Termination)) }
    }

    pub fn capture_game_terminal(
        &self,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Result<GameImage, GameCaptureFailure>> + 'static {
        let result = self.request(move |reply| Command::CaptureGameTerminal(width, height, reply));

        async move {
            result.await.unwrap_or(Err(GameCaptureFailure::Unavailable {
                message: "The runtime ended before the terminal capture.".to_owned(),
            }))
        }
    }

    pub fn set_breakpoints(&self, uri: &str, breakpoints: &[SourceBreakpoint]) -> Vec<Breakpoint> {
        let uri = uri.to_canonical();
        let mut table = self.state.breakpoints.borrow_mut();
        let set = table.set(uri.clone(), breakpoints);

        self.state.control.set_breakpoints(&uri, table.lines(&uri));
        drop(table);
        self.queue(Command::BreakpointChange);

        set
    }

    pub fn resume(&self) {
        self.queue(Command::Continue);
    }

    pub fn step(&self, mode: StepMode) {
        self.queue(Command::Step(mode));
    }

    pub fn pause(&self) {
        self.queue(Command::Pause);
    }

    /// Does nothing without a running simulated program.
    pub fn resize_terminal(&self, size: TerminalSize) {
        if let Some(terminal) = self.state.terminal.borrow().as_ref() {
            terminal.resize(size);
        }
    }

    pub fn terminate(&self) {
        self.queue(Command::Terminate);
    }

    pub fn request_stack_trace(
        &self,
    ) -> impl Future<Output = Result<Vec<StackFrame>, InspectionFailure>> + 'static {
        self.inspect(Command::StackTrace)
    }

    pub fn request_scopes(
        &self,
        frame: u32,
    ) -> impl Future<Output = Result<Vec<Scope>, InspectionFailure>> + 'static {
        self.inspect(move |reply| Command::Scopes(frame, reply))
    }

    pub fn request_variables(
        &self,
        reference: u32,
    ) -> impl Future<Output = Result<Vec<Variable>, InspectionFailure>> + 'static {
        self.inspect(move |reply| Command::Variables(reference, reply))
    }

    pub fn evaluate(
        &self,
        code: String,
    ) -> impl Future<Output = Result<Option<Evaluation>, EvaluationFailure>> + 'static {
        self.request_evaluation(move |reply| Command::Evaluate(code, reply))
    }

    pub fn set_variable(
        &self,
        reference: u32,
        name: String,
        value: String,
    ) -> impl Future<Output = Result<Variable, EvaluationFailure>> + 'static {
        self.request_evaluation(move |reply| Command::SetVariable(reference, name, value, reply))
    }

    pub(crate) fn queue(&self, command: Command) {
        if let Err(error) = self.commands.send(command) {
            error.0.refuse();
        }
    }

    fn request<T: 'static>(
        &self,
        command: impl FnOnce(Reply<T>) -> Command,
    ) -> impl Future<Output = Option<T>> + 'static {
        let (sender, receiver) = oneshot::channel();

        self.queue(command(Box::new(move |result| {
            let _ = sender.send(result);
        })));

        async move { receiver.await.ok() }
    }

    fn inspect<T: 'static>(
        &self,
        command: impl FnOnce(Reply<Result<T, InspectionFailure>>) -> Command,
    ) -> impl Future<Output = Result<T, InspectionFailure>> + 'static {
        let result = self.request(command);

        async move {
            result
                .await
                .unwrap_or(Err(InspectionFailure::ActiveProgram))
        }
    }

    fn request_evaluation<T: 'static>(
        &self,
        command: impl FnOnce(Reply<Result<T, EvaluationFailure>>) -> Command,
    ) -> impl Future<Output = Result<T, EvaluationFailure>> + 'static {
        let result = self.request(command);

        async move {
            result
                .await
                .unwrap_or(Err(EvaluationFailure::ActiveProgram))
        }
    }
}
