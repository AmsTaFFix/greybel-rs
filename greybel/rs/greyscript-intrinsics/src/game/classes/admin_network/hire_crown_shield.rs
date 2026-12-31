use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_public_ip;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::AdminHireCrownShield;

#[native(method)]
pub fn hire_crown_shield(
    vm: &mut Vm,
    this: &Value,
    guild: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    const NAME: &str = "hire_crown_shield";

    let Some(public_ip) = find_public_ip(vm, this, NAME) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let Some(guild) = guild.as_str() else {
        return Err(IntrinsicError::InvalidArguments(NAME));
    };
    let message = AdminHireCrownShield {
        program: program(vm)?,
        guild: guild.into(),
        public_ip: public_ip.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_admin_hire_crown_shield(&message),
        |_, outcome| outcome.into_value(NAME),
    ))
}
