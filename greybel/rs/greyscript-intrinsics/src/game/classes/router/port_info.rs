use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use crate::error::IntrinsicError;
use crate::game::client::receiver;
use crate::game::client::receiver::{find_method_receiver, resolve_receiver};
use crate::game::client::server::{program, respond, server};
use crate::protocol::RouterPortInfo;

#[native(method)]
pub fn port_info(vm: &mut Vm, this: &Value, port: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(port) = find_method_receiver::<receiver::Port>(vm, port, "port_number") else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let Some(router) = resolve_receiver::<receiver::Router>(vm, this)? else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let router = router.reference();

    if port.lan_ip.is_empty() {
        return Ok(NativeOutput::ready(Value::from("unknown unknown")));
    }

    let message = RouterPortInfo {
        program: program(vm)?,
        router,
        lan_ip: port.lan_ip.clone().into(),
        internal_port: port.internal_port,
    };

    Ok(respond(
        vm,
        server(vm)?.send_router_port_info(&message),
        |_, service| {
            service.map_or_else(
                || "unknown unknown".to_owned(),
                |service| format!("{} {}", service.service, service.version),
            )
        },
    ))
}
