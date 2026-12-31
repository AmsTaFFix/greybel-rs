use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;

#[native(method)]
pub fn set_visible(vm: &mut Vm, this: &Value, visible: &Value) -> Result<Value, IntrinsicError> {
    let Some(serial) = GuiCall::find_serial(vm, this, "set_visible") else {
        return Ok(Value::Null);
    };
    let Some(visible) = visible.as_number() else {
        return Err(IntrinsicError::InvalidArguments("set_visible"));
    };
    let Some(output) = GuiCall::find_output(vm) else {
        return Ok(Value::Null);
    };
    let is_success = output.gui().state().set_visible(serial, visible != 0.0);

    Ok(GuiCall::to_result(is_success))
}
