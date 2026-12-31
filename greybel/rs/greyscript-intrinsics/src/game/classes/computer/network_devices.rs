use std::fmt::Write as _;

use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_computer;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::{ComputerNetworkDevices, NetworkDevice};

#[native(method)]
pub fn network_devices(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(access) = find_computer(vm, this, "network_devices") else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = ComputerNetworkDevices {
        program: program(vm)?,
        computer: access.reference(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_computer_network_devices(&message),
        |_, devices: Option<Vec<NetworkDevice>>| {
            devices.map(|devices| {
                devices.iter().fold(String::new(), |mut text, device| {
                    let monitor = if device.monitor { "True" } else { "False" };

                    let _ = writeln!(text, "{} {} {monitor}", device.name, device.model);

                    text
                })
            })
        },
    ))
}
