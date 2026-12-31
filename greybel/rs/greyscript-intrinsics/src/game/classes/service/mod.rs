use greybel_interpreter::{Native, Value, Vm};

use crate::game::client::receiver;
use crate::game::client::receiver::find_receiver;
use crate::protocol::ObjectId;

mod install;
mod start;
mod stop;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("install_service", &install::install_service::NATIVE),
    ("start_service", &start::start_service::NATIVE),
    ("stop_service", &stop::stop_service::NATIVE),
];

fn find_service(vm: &Vm, this: &Value) -> Option<ObjectId> {
    find_receiver::<receiver::Service>(vm, this).map(|service| service.reference())
}
