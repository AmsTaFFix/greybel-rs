use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_file;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::FileSize;

#[native(method)]
pub fn size(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(file) = find_file(vm, this, "size") else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = FileSize {
        program: program(vm)?,
        file: file.reference(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_file_size(&message),
        |_, size| size,
    ))
}
