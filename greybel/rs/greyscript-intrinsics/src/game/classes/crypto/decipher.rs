use greybel_interpreter::{FromVm, NativeFuture, NativeOutput, Value, Vm, native};

use super::find_access;
use crate::error::IntrinsicError;
use crate::game::Terminal;
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::object;
use crate::game::client::server::{program, respond_later, server};
use crate::protocol::CryptoDecipher;

/// Sends the pending output first, after the script window's spacing, as `GreyInterpreter.Decipher` does.
#[native(method)]
pub fn decipher(
    vm: &mut Vm,
    this: &Value,
    #[name = "encryptPass"] hash: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) || hash.as_str().is_none() {
        return Ok(NativeOutput::ready(Value::Null));
    }

    LoginEncryption::deny_in(vm, "decipher")?;

    if find_access(vm, this).is_none() {
        return Ok(NativeOutput::ready(Value::Null));
    }

    let hash = hash.as_str().expect("the hash was checked above");

    let message = CryptoDecipher {
        program: program(vm)?,
        hash: hash.to_owned().into(),
    };
    let server = server(vm)?;
    let terminal = Terminal::from_vm(vm);

    Ok(Box::pin(async move {
        terminal.send_after_pause().await;

        respond_later(server.send_crypto_decipher(&message), |_, password| {
            password
        })
        .await
    }))
}
