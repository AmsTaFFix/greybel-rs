use std::ops::ControlFlow;

use greybel_interpreter::{Native, Value, Vm};
use greyhack_behaviour::check_password;

use crate::error::IntrinsicError;
use crate::game::client::check::{Proceed, stop};
use crate::game::client::receiver::{find_receiver, resolve_receiver};
use crate::game::client::server::refuse;
use crate::game::client::{object, receiver};
use crate::runtime::Handle;

mod aircrack;
mod aireplay;
mod airmon;
mod decipher;
mod decrypt;
mod encrypt;
mod is_encrypted;
mod smtp_user_list;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("decipher", &decipher::decipher::NATIVE),
    ("encrypt", &encrypt::encrypt::NATIVE),
    ("decrypt", &decrypt::decrypt::NATIVE),
    ("is_encrypted", &is_encrypted::is_encrypted::NATIVE),
    ("smtp_user_list", &smtp_user_list::smtp_user_list::NATIVE),
    ("airmon", &airmon::airmon::NATIVE),
    ("aireplay", &aireplay::aireplay::NATIVE),
    ("aircrack", &aircrack::aircrack::NATIVE),
];

pub(crate) fn find_access(vm: &Vm, this: &Value) -> Option<Handle> {
    find_receiver::<receiver::Crypto>(vm, this).cloned()
}

fn resolve_access(vm: &Vm, this: &Value) -> Result<Option<Handle>, IntrinsicError> {
    Ok(resolve_receiver::<receiver::Crypto>(vm, this)?.cloned())
}

struct FileKey {
    access: Handle,
    path: String,
    password: String,
}

fn parse_file_key(
    vm: &Vm,
    this: &Value,
    intrinsic: &'static str,
    path: &Value,
    password: &Value,
) -> Result<Proceed<FileKey>, IntrinsicError> {
    if !object::is_game_map(vm, this) {
        return Ok(stop(Value::Null));
    }

    let (Some(path), Some(password)) = (path.as_str(), password.as_str()) else {
        return Ok(stop(Value::Null));
    };

    if let Err(refusal) = check_password(password) {
        return refuse(intrinsic, &refusal).map(ControlFlow::Break);
    }

    let Some(access) = resolve_access(vm, this)? else {
        return Ok(stop(Value::Null));
    };

    if path.is_empty() {
        return Ok(stop(format!("{intrinsic}: Invalid file path")));
    }

    Ok(ControlFlow::Continue(FileKey {
        access,
        path: path.into(),
        password: password.into(),
    }))
}
