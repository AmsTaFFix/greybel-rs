use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::find_file;
use crate::error::IntrinsicError;
use crate::game::client::server::{program, respond, server};
use crate::protocol::FileDate;

#[native(method)]
pub fn date(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let Some(file) = find_file(vm, this, "date") else {
        return Ok(NativeOutput::ready(Value::Null));
    };
    let message = FileDate {
        program: program(vm)?,
        file: file.reference(),
    };

    Ok(respond(
        vm,
        server(vm)?.send_file_date(&message),
        |_, date| date,
    ))
}
