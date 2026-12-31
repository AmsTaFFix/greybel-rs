use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::{create_wallet_value, find_blockchain};
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::BlockchainCreateWallet;

#[native(method)]
pub fn create_wallet(
    vm: &mut Vm,
    this: &Value,
    user: &Value,
    password: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let Some(blockchain) = find_blockchain(vm, this) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = BlockchainCreateWallet {
        program: program(vm)?,
        blockchain,
        user: user.as_str().map(Into::into),
        password: password.as_str().map(Into::into),
    };

    Ok(respond(
        vm,
        server(vm)?.send_blockchain_create_wallet(&message),
        |vm, login| create_wallet_value(vm, "create_wallet", login),
    ))
}
