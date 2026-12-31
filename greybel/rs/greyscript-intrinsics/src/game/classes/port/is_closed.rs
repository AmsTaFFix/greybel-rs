use greybel_interpreter::{Value, Vm, native};

use super::find_port;
use crate::error::IntrinsicError;

#[native(method)]
pub fn is_closed(vm: &mut Vm, this: &Value) -> Result<Option<bool>, IntrinsicError> {
    Ok(find_port(vm, this)?.map(|port| port.closed))
}
