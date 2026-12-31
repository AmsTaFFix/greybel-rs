use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::{find_library, resolve_metaxploit};
use crate::error::IntrinsicError;
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::object;
use crate::game::client::server::{program, respond, server};
use crate::game::send_output;
use crate::protocol::{LibraryScan, MetaxploitScan};

#[native(method)]
pub fn scan(
    vm: &mut Vm,
    this: &Value,
    #[name = "metaLib"] meta_lib: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) || !object::is_game_map(vm, meta_lib) {
        return Ok(NativeOutput::ready(Value::Null));
    }

    LoginEncryption::deny_in(vm, "scan")?;

    let Some(library) = find_library(vm, meta_lib) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let Some(metaxploit) = resolve_metaxploit(vm, this)? else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    let message = MetaxploitScan {
        program: program(vm)?,
        metaxploit,
        library,
    };

    Ok(respond(
        vm,
        server(vm)?.send_metaxploit_scan(&message),
        |vm, scan: Option<LibraryScan>| {
            let Some(LibraryScan { addresses }) = scan else {
                return Value::Null;
            };

            send_output(vm);

            Value::List(
                vm.heap_mut()
                    .add_list(addresses.into_iter().map(Value::from).collect()),
            )
        },
    ))
}
