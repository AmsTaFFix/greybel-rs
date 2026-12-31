use std::ops::ControlFlow;

use greybel_interpreter::{IntoNativeResult, NativeFuture, NativeOutput};

pub(in crate::game) type Proceed<T> = ControlFlow<NativeFuture, T>;

pub(in crate::game) fn stop<T>(result: impl IntoNativeResult + 'static) -> Proceed<T> {
    ControlFlow::Break(NativeOutput::ready(result))
}

macro_rules! proceed {
    ($check:expr) => {
        match $check? {
            ::std::ops::ControlFlow::Continue(value) => value,
            ::std::ops::ControlFlow::Break(output) => return Ok(output),
        }
    };
}

pub(in crate::game) use proceed;
