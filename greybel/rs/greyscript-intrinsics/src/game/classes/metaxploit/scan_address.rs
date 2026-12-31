use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_library;
use crate::error::IntrinsicError;
use crate::game::client::failure::format_weakness;
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::object;
use crate::game::client::receiver::{self, find_receiver};
use crate::game::client::server::{program, respond, server};
use crate::protocol::{MetaxploitScanAddress, ZoneScan};

#[native(method)]
pub fn scan_address(
    vm: &mut Vm,
    this: &Value,
    #[name = "metaLib"] meta_lib: &Value,
    #[name = "memAddress"] address: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    if !object::is_game_map(vm, this) || !object::is_game_map(vm, meta_lib) {
        return Ok(NativeOutput::ready(Value::Null));
    }

    let Some(address) = address.as_str() else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    LoginEncryption::deny_in(vm, "scan_address")?;

    let Some(library) = find_library(vm, meta_lib) else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let metaxploit =
        find_receiver::<receiver::Metaxploit>(vm, this).map(|metaxploit| metaxploit.reference());

    let message = MetaxploitScanAddress {
        program: program(vm)?,
        metaxploit,
        library,
        address: address.into(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_metaxploit_scan_address(&message),
        |_, scan: Option<ZoneScan>| scan.map(|scan| format_zone_scan(&scan)),
    ))
}

fn format_zone_scan(scan: &ZoneScan) -> String {
    let mut text = "decompiling source...\nsearching unsecure values...\n".to_owned();

    for weakness in &scan.weaknesses {
        text.push_str("Unsafe check: ");
        text.push_str(&format_weakness(weakness));
        text.push('\n');
    }

    if scan.weaknesses.is_empty() && scan.zone_exists {
        text.push_str("No vulnerabilities were found.");
    }

    text
}
