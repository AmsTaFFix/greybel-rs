use tokio::sync::mpsc::UnboundedReceiver;

use crate::protocol::{
    Evaluation, EvaluationFailure, Exit, GameCaptureFailure, GameImage, InspectionFailure, Launch,
    LaunchFailure, Scope, StackFrame, StepMode, Variable,
};

pub(crate) type Reply<T> = Box<dyn FnOnce(T)>;

pub(crate) enum Command {
    Launch(Box<Launch<'static>>, Reply<Result<Exit, LaunchFailure>>),
    CaptureGameTerminal(u32, u32, Reply<Result<GameImage, GameCaptureFailure>>),
    Continue,
    Step(StepMode),
    Pause,
    Terminate,
    StackTrace(Reply<Result<Vec<StackFrame>, InspectionFailure>>),
    Scopes(u32, Reply<Result<Vec<Scope>, InspectionFailure>>),
    Variables(u32, Reply<Result<Vec<Variable>, InspectionFailure>>),
    Evaluate(String, Reply<Result<Option<Evaluation>, EvaluationFailure>>),
    SetVariable(
        u32,
        String,
        String,
        Reply<Result<Variable, EvaluationFailure>>,
    ),
    BreakpointChange,
}

impl Command {
    pub(crate) fn refuse(self) {
        match self {
            Self::Launch(_, reply) => reply(Err(LaunchFailure::Busy)),
            Self::CaptureGameTerminal(.., reply) => reply(Err(GameCaptureFailure::Unavailable {
                message: "No game terminal image is available.".to_owned(),
            })),
            Self::StackTrace(reply) => reply(Err(InspectionFailure::ActiveProgram)),
            Self::Scopes(_, reply) => reply(Err(InspectionFailure::ActiveProgram)),
            Self::Variables(_, reply) => reply(Err(InspectionFailure::ActiveProgram)),
            Self::Evaluate(_, reply) => reply(Err(EvaluationFailure::ActiveProgram)),
            Self::SetVariable(.., reply) => reply(Err(EvaluationFailure::ActiveProgram)),
            Self::Continue
            | Self::Step(_)
            | Self::Pause
            | Self::Terminate
            | Self::BreakpointChange => {}
        }
    }
}

pub(crate) struct CommandQueue(UnboundedReceiver<Command>);

impl CommandQueue {
    pub(super) fn new(commands: UnboundedReceiver<Command>) -> Self {
        Self(commands)
    }

    pub(crate) async fn recv(&mut self) -> Option<Command> {
        self.0.recv().await
    }

    pub(crate) async fn await_termination(&mut self, pause: impl Fn()) {
        loop {
            match self.recv().await {
                None | Some(Command::Terminate) => return,
                Some(Command::Pause) => pause(),
                Some(command) => command.refuse(),
            }
        }
    }
}
