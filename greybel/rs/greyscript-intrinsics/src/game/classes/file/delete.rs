use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_file;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::FileDelete;

#[native(method)]
pub fn delete(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(file) = find_file(vm, this, "delete") else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = FileDelete {
        program: program(vm)?,
        file: file.reference(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_file_delete(&message),
        |_, change| change.into_value("delete"),
    ))
}
