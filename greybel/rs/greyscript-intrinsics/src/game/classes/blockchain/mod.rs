use greybel_interpreter::{Native, Value, Vm};

use crate::error::IntrinsicError;
use crate::game::classes::wallet;
use crate::game::client::failure::create_failure_value;
use crate::game::client::receiver;
use crate::game::client::receiver::find_receiver;
use crate::protocol::{Figure, ObjectId, WalletLogin};

mod coin_price;
mod create_wallet;
mod delete_coin;
mod get_coin;
mod get_coin_name;
mod login_wallet;
mod mine_amount;
mod show_history;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("coin_price", &coin_price::coin_price::NATIVE),
    ("show_history", &show_history::show_history::NATIVE),
    ("amount_mined", &mine_amount::amount_mined::NATIVE),
    ("get_coin", &get_coin::get_coin::NATIVE),
    ("create_wallet", &create_wallet::create_wallet::NATIVE),
    ("login_wallet", &login_wallet::login_wallet::NATIVE),
    ("delete_coin", &delete_coin::delete_coin::NATIVE),
    ("get_coin_name", &get_coin_name::get_coin_name::NATIVE),
];

fn find_blockchain(vm: &Vm, this: &Value) -> Option<ObjectId> {
    find_receiver::<receiver::Blockchain>(vm, this).map(|access| access.reference())
}

pub(crate) fn create_figure_value(
    intrinsic: &'static str,
    figure: Figure,
) -> Result<Value, IntrinsicError> {
    Ok(match figure {
        Figure::Null => Value::Null,
        Figure::Number(number) => Value::from(number),
        Figure::Failure(failure) => create_failure_value(intrinsic, &failure)?,
    })
}

fn create_wallet_value(
    vm: &mut Vm,
    intrinsic: &'static str,
    login: WalletLogin,
) -> Result<Value, IntrinsicError> {
    match login {
        WalletLogin::Null => Ok(Value::Null),
        WalletLogin::Wallet(id) => wallet::create(vm, id),
        WalletLogin::Failure(failure) => create_failure_value(intrinsic, &failure),
    }
}
