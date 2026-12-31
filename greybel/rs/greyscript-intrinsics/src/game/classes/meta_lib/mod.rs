use greybel_interpreter::{Native, Value, Vm};

use crate::game::client::receiver;
use crate::game::client::receiver::find_receiver;
use crate::protocol::ObjectId;

mod debug_tools;
mod is_patched;
mod lib_name;
mod overflow;
mod version;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("lib_name", &lib_name::lib_name::NATIVE),
    ("version", &version::version::NATIVE),
    ("debug_tools", &debug_tools::debug_tools::NATIVE),
    ("is_patched", &is_patched::is_patched::NATIVE),
    ("overflow", &overflow::overflow::NATIVE),
];

fn find_library(vm: &Vm, this: &Value) -> Option<ObjectId> {
    find_receiver::<receiver::MetaLib>(vm, this).map(|library| library.reference())
}
