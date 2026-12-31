use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::{create_wallet_value, find_blockchain};
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::BlockchainLoginWallet;

#[native(method)]
pub fn login_wallet(
    vm: &mut Vm,
    this: &Value,
    user: &Value,
    password: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let Some(blockchain) = find_blockchain(vm, this) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = BlockchainLoginWallet {
        program: program(vm)?,
        blockchain,
        user: user.as_str().map(Into::into),
        password: password.as_str().map(Into::into),
    };

    Ok(respond(
        vm,
        server(vm)?.send_blockchain_login_wallet(&message),
        |vm, login| create_wallet_value(vm, "login_wallet", login),
    ))
}
