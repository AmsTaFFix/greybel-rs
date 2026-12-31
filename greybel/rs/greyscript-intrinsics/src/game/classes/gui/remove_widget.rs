use greybel_interpreter::{Value, Vm, native};

use super::GuiCall;

#[native(method)]
pub fn remove_widget(vm: &mut Vm, this: &Value) -> Value {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "remove"),
        GuiCall::find_output(vm),
    ) else {
        return Value::Null;
    };

    GuiCall::to_result(output.gui().state().remove_widget(serial))
}
