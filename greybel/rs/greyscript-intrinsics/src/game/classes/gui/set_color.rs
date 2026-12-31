use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;

#[native(method)]
pub fn set_color(vm: &mut Vm, this: &Value, color: &Value) -> Result<Value, IntrinsicError> {
    let Some(serial) = GuiCall::find_serial(vm, this, "set_color") else {
        return Ok(Value::Null);
    };
    let Some(color) = color.as_str() else {
        return Err(IntrinsicError::InvalidArguments("set_color"));
    };
    let Some(output) = GuiCall::find_output(vm) else {
        return Ok(Value::Null);
    };
    let is_success = output.gui().state().set_color(serial, color.to_owned())?;

    Ok(GuiCall::to_result(is_success))
}
