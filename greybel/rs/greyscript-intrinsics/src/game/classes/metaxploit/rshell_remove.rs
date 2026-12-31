use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::resolve_metaxploit;
use crate::error::IntrinsicError;
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::object::{self, GameObject};
use crate::game::client::server::{program, raise, server, settle};
use crate::protocol::{MetaxploitRshellRemove, RshellRemoveSelection};

#[native(method)]
pub fn rshell_remove(
    vm: &mut Vm,
    this: &Value,
    shells: Option<&Value>,
) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) {
        return Ok(NativeOutput::ready(Value::Null));
    }

    LoginEncryption::deny_in(vm, "rshell_remove")?;

    let Some(metaxploit) = resolve_metaxploit(vm, this)? else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let shells = parse_selection(vm, shells);
    let message = MetaxploitRshellRemove {
        program: program(vm)?,
        metaxploit,
        shells,
    };

    Ok(settle(
        server(vm)?.send_metaxploit_rshell_remove(&message),
        |_, result| {
            result
                .map_err(|failure| raise("rshell_remove", failure))?
                .into_value("rshell_remove")
        },
    ))
}

fn parse_selection(vm: &Vm, shells: Option<&Value>) -> RshellRemoveSelection {
    let Some(shells) = shells else {
        return RshellRemoveSelection::All;
    };
    let Value::List(list) = shells else {
        return RshellRemoveSelection::InvalidType;
    };
    let mut ids = Vec::new();

    for value in list.items(vm.heap()) {
        match object::find_object(vm, value) {
            Some(GameObject::Shell(access)) if access.computer.is_some() => {
                ids.push(access.reference());
            }
            _ => return RshellRemoveSelection::InvalidItem,
        }
    }

    RshellRemoveSelection::Shells(ids)
}
