use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;

#[native(method)]
pub fn set_enabled(
    vm: &mut Vm,
    this: &Value,
    #[name = "enabled"] state: &Value,
) -> Result<Value, IntrinsicError> {
    let Some(serial) = GuiCall::find_serial(vm, this, "set_enabled") else {
        return Ok(Value::Null);
    };
    let Some(state) = state.as_number() else {
        return Err(IntrinsicError::InvalidArguments("set_enabled"));
    };
    let Some(output) = GuiCall::find_output(vm) else {
        return Ok(Value::Null);
    };
    let is_success = output.gui().state().enable(serial, state != 0.0)?;

    Ok(GuiCall::to_result(is_success))
}
