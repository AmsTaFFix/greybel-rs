use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;

#[native(method)]
pub fn show_window(vm: &mut Vm, this: &Value) -> Value {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "show"),
        GuiCall::find_output(vm),
    ) else {
        return Value::Null;
    };

    GuiCall::to_result(output.gui().state().show_window(serial))
}
