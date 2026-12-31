use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::{find_wallet_id, validate_password_argument};
use crate::error::IntrinsicError;
use crate::game::client::check::proceed;
use crate::game::client::server::{program, respond, server};
use crate::protocol::WalletResetPassword;

#[native(method)]
pub fn reset_password(
    vm: &mut Vm,
    this: &Value,
    #[name = "newPassword"] new_password: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let Some(id) = find_wallet_id(vm, this) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let password = proceed!(validate_password_argument(new_password));

    let message = WalletResetPassword {
        program: program(vm)?,
        wallet: id,
        password: password.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_wallet_reset_password(&message),
        |_, outcome| outcome.into_value("reset_password"),
    ))
}
