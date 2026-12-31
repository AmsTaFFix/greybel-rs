use greybel_interpreter::{Native, Value, Vm};

use crate::game::client::receiver::{self, find_receiver};
use crate::runtime::Handle;

mod apply_patch;
mod payload;
mod scan_debuglib;
mod unit_testing;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("scan", &scan_debuglib::scan_debuglib::NATIVE),
    ("apply_patch", &apply_patch::apply_patch::NATIVE),
    ("unit_testing", &unit_testing::unit_testing::NATIVE),
    ("payload", &payload::payload::NATIVE),
];

fn find_reference<'v>(vm: &'v Vm, this: &Value) -> Option<&'v Handle> {
    find_receiver::<receiver::DebugLibrary>(vm, this)
}
