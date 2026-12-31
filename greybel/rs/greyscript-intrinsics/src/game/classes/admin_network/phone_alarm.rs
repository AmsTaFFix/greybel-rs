use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::{create_alarm_map, find_public_ip};
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::AdminPhoneAlarm;

#[native(method)]
pub fn phone_alarm(
    vm: &mut Vm,
    this: &Value,
    user: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    const NAME: &str = "phone_alarm";

    let Some(public_ip) = find_public_ip(vm, this, NAME) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let Some(user) = user.as_str() else {
        return Err(IntrinsicError::InvalidArguments(NAME));
    };
    let message = AdminPhoneAlarm {
        program: program(vm)?,
        public_ip: public_ip.into(),
        user: user.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_admin_phone_alarm(&message),
        create_alarm_map,
    ))
}
