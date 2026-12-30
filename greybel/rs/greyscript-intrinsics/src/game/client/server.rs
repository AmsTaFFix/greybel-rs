use std::rc::Rc;

use duplex_channel::PendingResponse;
use duplex_transport::Error;
use greybel_interpreter::{IntoNativeResult, NativeFuture, NativeOutput, Value, Vm};
use greyhack_behaviour::Refusal;

use crate::error::IntrinsicError;
use crate::game::client::failure::{
    create_failure_value, format_coin_status, format_failure, format_refusal,
};
use crate::game::game;
use crate::protocol::{Failure, Outcome, ProgramChannel, ProgramId, ScriptFailure};

pub(in crate::game) fn server(vm: &Vm) -> Result<Rc<dyn ProgramChannel>, IntrinsicError> {
    Ok(Rc::clone(game(vm)?.server.channel()))
}

pub(in crate::game) fn program(vm: &Vm) -> Result<ProgramId, IntrinsicError> {
    Ok(game(vm)?.program)
}

pub(in crate::game) type Operation<R> = PendingResponse<R, ScriptFailure>;

pub(in crate::game) fn respond<R, T>(
    _vm: &Vm,
    request: Result<Operation<R>, Error>,
    finish: impl FnOnce(&mut Vm, R) -> T + 'static,
) -> NativeFuture
where
    R: 'static,
    T: IntoNativeResult + 'static,
{
    respond_later(request, finish)
}

/// `respond` for a request sent after the call returned its future.
pub(in crate::game) fn respond_later<R, T>(
    request: Result<Operation<R>, Error>,
    finish: impl FnOnce(&mut Vm, R) -> T + 'static,
) -> NativeFuture
where
    R: 'static,
    T: IntoNativeResult + 'static,
{
    settle(request, move |vm, result| match result {
        Ok(response) => Ok(finish(vm, response)),
        Err(ScriptFailure::ConnectionInterrupted) => Err(INTERRUPTION),
        Err(ScriptFailure::ProgramEnded) => Err(PROGRAM_END),
        Err(ScriptFailure::GameCrash) => Err(IntrinsicError::GameCrash),
        Err(failure) => Err(IntrinsicError::UnexpectedFailure(failure)),
    })
}

pub(in crate::game) fn settle<R, T>(
    request: Result<Operation<R>, Error>,
    finish: impl FnOnce(&mut Vm, Result<R, ScriptFailure>) -> T + 'static,
) -> NativeFuture
where
    R: 'static,
    T: IntoNativeResult + 'static,
{
    Box::pin(async move {
        let response = match request {
            Ok(request) => match request.await {
                Ok(response) => Ok(Ok(response)),
                Err(Error::Failure(failure)) => Ok(Err(failure)),
                Err(error) => Err(IntrinsicError::GameServer(error)),
            },
            Err(error) => Err(IntrinsicError::GameServer(error.cast_failure())),
        };

        NativeOutput::with_vm(move |vm: &mut Vm| match response {
            Ok(Err(ScriptFailure::Refused(failure))) => {
                Ok(Value::from(format_refused_failure(&failure)?))
            }
            Ok(response) => finish(vm, response).into_native_result(vm.heap_mut()),
            Err(error) => Err(error.into()),
        })
    })
}

pub(in crate::game) async fn operate<R>(
    intrinsic: &'static str,
    request: Result<Operation<R>, Error>,
) -> Result<R, IntrinsicError>
where
    R: 'static,
{
    match request {
        Ok(request) => request.await.map_err(|error| match error {
            Error::Failure(failure) => raise(intrinsic, failure),
            error => IntrinsicError::GameServer(error),
        }),
        Err(error) => Err(IntrinsicError::GameServer(error.cast_failure())),
    }
}

pub(in crate::game) fn refuse(
    intrinsic: &'static str,
    refusal: &Refusal,
) -> Result<NativeFuture, IntrinsicError> {
    Ok(NativeOutput::ready(format_refusal(intrinsic, refusal)?))
}

pub(in crate::game) fn raise(intrinsic: &'static str, failure: ScriptFailure) -> IntrinsicError {
    match failure {
        ScriptFailure::TooManyFolders => IntrinsicError::TooManyFolders(intrinsic),
        ScriptFailure::NoConnection => IntrinsicError::NoConnection(intrinsic),
        ScriptFailure::InvalidArguments => IntrinsicError::InvalidArguments(intrinsic),
        ScriptFailure::NoAccess => IntrinsicError::NoAccess(intrinsic),
        ScriptFailure::WifiCardInactive => IntrinsicError::WifiCardInactive,
        ScriptFailure::ConnectionInterrupted => INTERRUPTION,
        ScriptFailure::ProgramEnded => PROGRAM_END,
        ScriptFailure::GameCrash => IntrinsicError::GameCrash,
        ScriptFailure::Refused(failure) => IntrinsicError::UnreturnedRefusal { intrinsic, failure },
    }
}

const INTERRUPTION: IntrinsicError = IntrinsicError::Message("remote connection interrupted");

const PROGRAM_END: IntrinsicError = IntrinsicError::Message("the program has ended");

fn format_refused_failure(failure: &Failure) -> Result<String, IntrinsicError> {
    match failure {
        Failure::Economy(failure) => Ok(format_coin_status(failure)),
        failure => format_failure("", failure),
    }
}

impl Outcome {
    pub(in crate::game) fn into_value(
        self,
        intrinsic: &'static str,
    ) -> Result<Value, IntrinsicError> {
        Ok(match self {
            Self::Null => Value::Null,
            Self::True => Value::TRUE,
            Self::False => Value::FALSE,
            Self::Failure(failure) => create_failure_value(intrinsic, &failure)?,
        })
    }

    pub(in crate::game) fn into_value_or_empty(
        self,
        intrinsic: &'static str,
    ) -> Result<Value, IntrinsicError> {
        match self {
            Self::True => Ok(Value::from("")),
            outcome => outcome.into_value(intrinsic),
        }
    }
}
