use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use crate::error::IntrinsicError;
use crate::game::classes::admin;
use crate::game::game;

#[native]
pub fn get_internal_greybel(vm: &mut Vm) -> Result<NativeFuture, IntrinsicError> {
    if !game(vm)?.admin {
        return Ok(NativeOutput::ready(Value::Null));
    }

    Ok(NativeOutput::ready(admin::create(vm)))
}
