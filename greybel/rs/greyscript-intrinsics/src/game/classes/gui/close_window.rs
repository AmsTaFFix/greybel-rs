use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;

#[native(method)]
pub fn close_window(vm: &mut Vm, this: &Value) -> Value {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "close"),
        GuiCall::find_output(vm),
    ) else {
        return Value::Null;
    };

    GuiCall::to_result(output.gui().state().close_window(serial))
}
