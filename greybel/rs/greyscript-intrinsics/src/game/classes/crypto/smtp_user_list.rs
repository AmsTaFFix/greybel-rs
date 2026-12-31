use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};
use greyhack_behaviour::is_valid_ip;

use super::resolve_access;
use crate::error::IntrinsicError;
use crate::game::client::failure::format_smtp_failure;
use crate::game::client::object;
use crate::game::client::server::{program, respond, server};
use crate::protocol::{CryptoSmtpUserList, SmtpUserList};

#[native(method)]
pub fn smtp_user_list(
    vm: &mut Vm,
    this: &Value,
    #[name = "ipAddress"] address: &Value,
    port: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) {
        return Ok(NativeOutput::ready(Value::Null));
    }

    let (Some(address), Some(port)) = (address.as_str(), port.as_int()) else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    if address.is_empty() || !is_valid_ip(address) {
        return Ok(NativeOutput::ready("Error: Invalid ip address"));
    }

    let Some(access) = resolve_access(vm, this)? else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    let message = CryptoSmtpUserList {
        program: program(vm)?,
        crypto: access.reference(),
        address: address.into(),
        port: u16::try_from(port).unwrap_or(0),
    };

    Ok(respond(
        vm,
        server(vm)?.send_crypto_smtp_user_list(&message),
        |vm, users| match users {
            SmtpUserList::Users(users) => {
                let users = users.into_iter().map(Value::from).collect();

                Value::List(vm.heap_mut().add_list(users))
            }
            SmtpUserList::Failure(failure) => Value::from(format_smtp_failure(failure)),
        },
    ))
}
