use greybel_interpreter::{Value, Vm, native};

use super::find_shell;
use crate::game::client::object;

#[native(method)]
pub fn host_computer(vm: &mut Vm, this: &Value) -> Value {
    find_shell(vm, this, "host_computer").map_or(Value::Null, |access| {
        object::create_computer(vm, access.into_host_computer())
    })
}
