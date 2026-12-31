use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;

#[native(method)]
pub fn get_value(vm: &mut Vm, this: &Value) -> Value {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "get_value"),
        GuiCall::find_output(vm),
    ) else {
        return Value::Null;
    };
    let value = output.gui().state().find_value(serial);

    value.map_or(Value::Null, GuiCall::to_value)
}
