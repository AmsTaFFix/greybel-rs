use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;
use crate::game::client::gui::{GuiError, GuiState, ValueLimit};

/// The length is checked before the widget is looked up.
#[native(method)]
pub fn set_text(vm: &mut Vm, this: &Value, text: &Value) -> Result<Value, IntrinsicError> {
    let Some(serial) = GuiCall::find_serial(vm, this, "set_text") else {
        return Ok(Value::Null);
    };
    let Some(text) = text.as_str() else {
        return Err(IntrinsicError::InvalidArguments("set_text"));
    };

    if ValueLimit::count_units(text) > GuiState::MAX_TEXT_LENGTH {
        return Err(GuiError::TextLength("set_text").into());
    }

    let Some(output) = GuiCall::find_output(vm) else {
        return Ok(Value::Null);
    };
    let is_success = output.gui().state().set_text(serial, text.to_owned())?;

    Ok(GuiCall::to_result(is_success))
}
