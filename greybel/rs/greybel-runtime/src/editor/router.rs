use duplex_channel::{NextMessage, NextNotification, Responder};
use duplex_transport::Driver;
use greybel_terminal_extension::TerminalSize;

use super::EditorHost;
use crate::protocol::{
    Breakpoint, CaptureGameTerminal, Continue, Evaluate, Evaluation, EvaluationFailure, Exit,
    GameCaptureFailure, GameImage, InspectionFailure, Launch, LaunchFailure, Pause, ResizeTerminal,
    RunnerRouter, Scope, Scopes, SetBreakpoints, SetVariable, StackFrame, StackTrace, Step,
    Terminate, Variable, Variables,
};
use crate::runtime::{Command, Controller, Reply};

pub(super) struct RunnerHandler<D: Driver>(pub(super) Controller<EditorHost<D>>);

fn create_reply<R: 'static, F: 'static>(responder: Responder<R, F>) -> Reply<Result<R, F>> {
    Box::new(move |result| match result {
        Ok(response) => responder.respond(response),
        Err(failure) => responder.fail(failure),
    })
}

impl<D: Driver> RunnerRouter for RunnerHandler<D> {
    fn handle_launch(
        &self,
        message: Launch<'static>,
        responder: Responder<Exit, LaunchFailure>,
        _next: NextMessage<Launch<'static>>,
    ) {
        self.0
            .queue(Command::Launch(Box::new(message), create_reply(responder)));
    }

    fn handle_capture_game_terminal(
        &self,
        message: CaptureGameTerminal,
        responder: Responder<GameImage, GameCaptureFailure>,
        _next: NextMessage<CaptureGameTerminal>,
    ) {
        self.0.queue(Command::CaptureGameTerminal(
            message.width,
            message.height,
            create_reply(responder),
        ));
    }

    fn handle_set_breakpoints(
        &self,
        message: SetBreakpoints<'static>,
        responder: Responder<Vec<Breakpoint>>,
        _next: NextMessage<SetBreakpoints<'static>>,
    ) {
        responder.respond(self.0.set_breakpoints(&message.uri, &message.breakpoints));
    }

    fn handle_set_variable(
        &self,
        message: SetVariable<'static>,
        responder: Responder<Variable, EvaluationFailure>,
        _next: NextMessage<SetVariable<'static>>,
    ) {
        self.0.queue(Command::SetVariable(
            message.reference,
            message.name.into_owned(),
            message.value.into_owned(),
            create_reply(responder),
        ));
    }

    fn handle_continue(&self, _message: Continue, _next: NextNotification<Continue>) {
        self.0.resume();
    }

    fn handle_step(&self, message: Step, _next: NextNotification<Step>) {
        self.0.step(message.mode);
    }

    fn handle_pause(&self, _message: Pause, _next: NextNotification<Pause>) {
        self.0.pause();
    }

    fn handle_resize_terminal(
        &self,
        message: ResizeTerminal,
        _next: NextNotification<ResizeTerminal>,
    ) {
        self.0
            .resize_terminal(TerminalSize::new(message.size.width, message.size.height));
    }

    fn handle_terminate(&self, _message: Terminate, _next: NextNotification<Terminate>) {
        self.0.terminate();
    }

    fn handle_stack_trace(
        &self,
        _message: StackTrace,
        responder: Responder<Vec<StackFrame>, InspectionFailure>,
        _next: NextMessage<StackTrace>,
    ) {
        self.0.queue(Command::StackTrace(create_reply(responder)));
    }

    fn handle_scopes(
        &self,
        message: Scopes,
        responder: Responder<Vec<Scope>, InspectionFailure>,
        _next: NextMessage<Scopes>,
    ) {
        self.0
            .queue(Command::Scopes(message.frame, create_reply(responder)));
    }

    fn handle_variables(
        &self,
        message: Variables,
        responder: Responder<Vec<Variable>, InspectionFailure>,
        _next: NextMessage<Variables>,
    ) {
        self.0.queue(Command::Variables(
            message.reference,
            create_reply(responder),
        ));
    }

    fn handle_evaluate(
        &self,
        message: Evaluate<'static>,
        responder: Responder<Option<Evaluation>, EvaluationFailure>,
        _next: NextMessage<Evaluate<'static>>,
    ) {
        self.0.queue(Command::Evaluate(
            message.code.into_owned(),
            create_reply(responder),
        ));
    }
}
