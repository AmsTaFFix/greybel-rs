use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::resolve_account_after_cooldown;
use crate::error::IntrinsicError;
use crate::game::client::check::proceed;
use crate::game::client::object;
use crate::game::client::server::{program, respond, server};
use crate::protocol::MetaMailDeleteAll;

#[native(method)]
pub fn delete_all(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) {
        return Ok(NativeOutput::ready(Value::Null));
    }

    let mail = proceed!(resolve_account_after_cooldown(vm, this));

    let message = MetaMailDeleteAll {
        program: program(vm)?,
        mail,
    };

    Ok(respond(
        vm,
        server(vm)?.send_meta_mail_delete_all(&message),
        |_, outcome| outcome.into_value("delete_all"),
    ))
}
