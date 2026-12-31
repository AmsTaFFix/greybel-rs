use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;

/// Validate items before widget lookup; reset selection to dropdown item 0 or no list item.
#[native(method)]
pub fn set_items(vm: &mut Vm, this: &Value, items: &Value) -> Result<Value, IntrinsicError> {
    let Some(serial) = GuiCall::find_serial(vm, this, "set_items") else {
        return Ok(Value::Null);
    };
    let Some(items) = GuiCall::read_items(vm.heap(), items, "set_items")? else {
        return Err(IntrinsicError::InvalidArguments("set_items"));
    };
    let Some(output) = GuiCall::find_output(vm) else {
        return Ok(Value::Null);
    };
    let is_success = output.gui().state().set_items(serial, items)?;

    Ok(GuiCall::to_result(is_success))
}
