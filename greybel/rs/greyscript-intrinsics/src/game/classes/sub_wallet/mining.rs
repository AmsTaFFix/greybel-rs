use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_sub_wallet;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::game::send_output;
use crate::protocol::{Outcome, SubWalletMining};

#[native(method)]
pub fn mining(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(sub_wallet) = find_sub_wallet(vm, this) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = SubWalletMining {
        program: program(vm)?,
        sub_wallet,
    };

    Ok(respond(
        vm,
        server(vm)?.send_sub_wallet_mining(&message),
        |vm, outcome| {
            if matches!(outcome, Outcome::True) {
                send_output(vm);
            }

            outcome.into_value("mining")
        },
    ))
}
