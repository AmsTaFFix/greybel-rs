use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::resolve_access;
use crate::error::IntrinsicError;
use crate::game::client::object;
use crate::game::client::server::{program, respond, server};
use crate::protocol::CryptoAirmon;

#[native(method)]
pub fn airmon(
    vm: &mut Vm,
    this: &Value,
    option: &Value,
    device: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) {
        return Ok(NativeOutput::ready(false));
    }

    let (Some(option), Some(device)) = (option.as_str(), device.as_str()) else {
        return Ok(NativeOutput::ready(false));
    };

    if option.is_empty() || device.is_empty() || device.len() > 5 {
        return Ok(NativeOutput::ready(false));
    }

    let Some(access) = resolve_access(vm, this)? else {
        return Ok(NativeOutput::ready(false));
    };

    let message = CryptoAirmon {
        program: program(vm)?,
        crypto: access.reference(),
        start: option == "start",
        device: device.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_crypto_airmon(&message),
        |_, outcome| outcome.into_value("airmon"),
    ))
}
