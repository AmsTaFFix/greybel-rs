use greybel_interpreter::{Native, Value, Vm};

use crate::error::IntrinsicError;
use crate::game::client::object::{GameObject, Kind};
use crate::game::client::receiver::resolve_receiver;
use crate::game::client::{object, receiver};
use crate::protocol::Port;

mod get_lan_ip;
mod is_closed;
mod port_number;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("get_lan_ip", &get_lan_ip::get_lan_ip::NATIVE),
    ("is_closed", &is_closed::is_closed::NATIVE),
    ("port_number", &port_number::port_number::NATIVE),
];

fn find_port<'v>(vm: &'v Vm, this: &Value) -> Result<Option<&'v Port>, IntrinsicError> {
    resolve_receiver::<receiver::Port>(vm, this)
}

pub(crate) fn create(vm: &mut Vm, port: Port) -> Value {
    object::create(vm, Kind::Port, GameObject::Port(port))
}
