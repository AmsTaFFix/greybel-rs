use greybel_interpreter::{Native, Value, Vm};

use crate::error::IntrinsicError;
use crate::game::client::receiver;
use crate::game::client::receiver::{find_method_receiver, find_receiver, resolve_receiver};
use crate::protocol::ObjectId;

mod load;
mod net_use;
mod rshell_client;
mod rshell_remove;
mod rshell_server;
mod scan;
mod scan_address;
mod sniffer;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("load", &load::load::NATIVE),
    ("scan", &scan::scan::NATIVE),
    ("scan_address", &scan_address::scan_address::NATIVE),
    ("net_use", &net_use::net_use::NATIVE),
    ("rshell_client", &rshell_client::rshell_client::NATIVE),
    ("rshell_remove", &rshell_remove::rshell_remove::NATIVE),
    ("rshell_server", &rshell_server::rshell_server::NATIVE),
    ("sniffer", &sniffer::sniffer::NATIVE),
];

fn find_metaxploit(vm: &Vm, this: &Value) -> Option<ObjectId> {
    find_receiver::<receiver::Metaxploit>(vm, this).map(|metaxploit| metaxploit.reference())
}

fn resolve_metaxploit(vm: &Vm, this: &Value) -> Result<Option<ObjectId>, IntrinsicError> {
    Ok(
        resolve_receiver::<receiver::Metaxploit>(vm, this)?
            .map(|metaxploit| metaxploit.reference()),
    )
}

fn find_library(vm: &Vm, meta_lib: &Value) -> Option<ObjectId> {
    find_method_receiver::<receiver::MetaLib>(vm, meta_lib, "lib_name")
        .map(|library| library.reference())
}
