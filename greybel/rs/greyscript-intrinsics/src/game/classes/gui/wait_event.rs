use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;
use crate::game::client::login_encryption::LoginEncryption;

/// Grey Hack `GreyInterpreter.WaitGuiEvent`: flush output before waiting; an invisible window waits until the run ends.
#[native(method)]
pub fn wait_event(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "wait_event"),
        GuiCall::find_output(vm),
    ) else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    LoginEncryption::deny_in(vm, "wait_event")?;

    let inbox = output.gui().inbox();

    Ok(Box::pin(async move {
        loop {
            if let Some(event) = output.gui().take_event(serial) {
                return NativeOutput::with_vm(move |vm| GuiCall::create_event(vm, event));
            }

            if !output.gui().state().has_window(serial) {
                return NativeOutput::new(Value::Null);
            }

            output.send_after_pause().await;
            output.gui().read_events().await;

            let Some(event) = inbox.next().await else {
                return NativeOutput::new(Value::Null);
            };

            output.gui().add_event(event);
        }
    }))
}
