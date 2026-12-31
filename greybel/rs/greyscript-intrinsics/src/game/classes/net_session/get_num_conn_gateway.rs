use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_session;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::NetSessionGetNumConnGateway;

#[native(method)]
pub fn get_num_conn_gateway(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(target) = find_session(vm, this) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = NetSessionGetNumConnGateway {
        program: program(vm)?,
        net_session: target.reference(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_net_session_get_num_conn_gateway(&message),
        |_, count| count,
    ))
}
