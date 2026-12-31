use build::NATIVE as BUILD;
use connect_service::NATIVE as CONNECT_SERVICE;
use greybel_interpreter::{Native, Value, Vm};
use launch::LAUNCH;
use start_terminal::START_TERMINAL;

use crate::game::client::object::Access;
use crate::game::client::receiver;
use crate::game::client::receiver::find_method_receiver;

mod build;
mod connect_service;
mod host_computer;
mod launch;

pub(crate) use launch::{CachedCode, LaunchCache, create_launch_key};

mod ping;
mod scp;
mod start_terminal;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("host_computer", &host_computer::host_computer::NATIVE),
    ("connect_service", &CONNECT_SERVICE),
    ("ping", &ping::ping::NATIVE),
    ("scp", &scp::scp::NATIVE),
    ("launch", &LAUNCH),
    ("start_terminal", &START_TERMINAL),
    ("build", &BUILD),
];

pub(crate) const FTP_METHODS: &[(&str, &Native)] = &[
    ("scp", &scp::scp::NATIVE),
    ("host_computer", &host_computer::host_computer::NATIVE),
];

fn find_shell(vm: &Vm, this: &Value, method: &str) -> Option<Access> {
    find_method_receiver::<receiver::Shell>(vm, this, method).cloned()
}
