use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_wallet_id;
use crate::error::IntrinsicError;
use crate::game::classes::blockchain::create_figure_value;
use crate::game::client::server::{program, respond, server};
use crate::protocol::WalletShowNodes;

#[native(method)]
pub fn show_nodes(
    vm: &mut Vm,
    this: &Value,
    #[name = "coinName"] coin: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let (Some(id), Some(coin)) = (find_wallet_id(vm, this), coin.as_str()) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = WalletShowNodes {
        program: program(vm)?,
        wallet: id,
        coin: coin.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_wallet_show_nodes(&message),
        |_, nodes| create_figure_value("show_nodes", nodes),
    ))
}
