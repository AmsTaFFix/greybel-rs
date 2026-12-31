use std::fmt::Write as _;

use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_computer;
use crate::error::IntrinsicError;
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::server::{program, respond, server};
use crate::protocol::ComputerShowProcs;

#[native(method)]
pub fn show_procs(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(access) = find_computer(vm, this, "show_procs") else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    LoginEncryption::deny_in(vm, "show_procs")?;

    let message = ComputerShowProcs {
        program: program(vm)?,
        computer: access.reference(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_computer_show_procs(&message),
        |_, processes| {
            processes.map(|processes| {
                let mut out = PROCESS_HEADER.to_owned();

                for process in processes {
                    let _ = write!(
                        out,
                        "\n{} {} {}% {}% {}",
                        process.user,
                        process.pid,
                        format_one_decimal_f32(process.cpu),
                        format_one_decimal(process.memory),
                        process.name
                    );
                }

                out
            })
        },
    ))
}

const PROCESS_HEADER: &str = "USER PID CPU MEM COMMAND";

fn format_one_decimal(value: f64) -> String {
    mono_number::format_f64(value, "N1").expect("N1 applies to floats")
}

fn format_one_decimal_f32(value: f32) -> String {
    mono_number::format_f32(value, "N1").expect("N1 applies to floats")
}

#[cfg(test)]
#[path = "tests/show_procs.rs"]
mod tests;
