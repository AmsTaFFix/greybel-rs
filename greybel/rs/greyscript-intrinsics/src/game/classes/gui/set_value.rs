use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;

/// A value of the wrong type fails as `invalid value`, not "Invalid arguments".
#[native(method)]
pub fn set_value(vm: &mut Vm, this: &Value, value: &Value) -> Result<Value, IntrinsicError> {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "set_value"),
        GuiCall::find_output(vm),
    ) else {
        return Ok(Value::Null);
    };
    let is_success = output.gui().state().set_value(serial, value)?;

    Ok(GuiCall::to_result(is_success))
}
