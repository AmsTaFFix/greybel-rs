use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_wallet_id;
use crate::error::IntrinsicError;
use crate::game::classes::blockchain::create_figure_value;
use crate::game::client::server::{program, respond, server};
use crate::protocol::WalletGetBalance;

#[native(method)]
pub fn get_balance(
    vm: &mut Vm,
    this: &Value,
    #[name = "coinName"] coin: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let (Some(id), Some(coin)) = (find_wallet_id(vm, this), coin.as_str()) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = WalletGetBalance {
        program: program(vm)?,
        wallet: id,
        coin: coin.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_wallet_get_balance(&message),
        |_, balance| create_figure_value("get_balance", balance),
    ))
}
