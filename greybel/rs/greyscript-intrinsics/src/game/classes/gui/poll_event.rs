use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};

use super::GuiCall;
use crate::error::IntrinsicError;
use crate::game::client::login_encryption::LoginEncryption;

/// Grey Hack `GreyInterpreter.PollGuiEvent`; host requests are at least 100 ms apart.
#[native(method)]
pub fn poll_event(vm: &mut Vm, this: &Value) -> Result<NativeFuture, IntrinsicError> {
    let (Some(serial), Some(output)) = (
        GuiCall::find_serial(vm, this, "poll_event"),
        GuiCall::find_output(vm),
    ) else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    LoginEncryption::deny_in(vm, "poll_event")?;

    let gui = output.gui();
    let now = vm.clock().now();

    if let Some(event) = gui.take_event(serial) {
        return Ok(NativeOutput::ready(GuiCall::create_event(vm, event)));
    }

    if !gui.state().has_window(serial) || !gui.can_poll(now) {
        return Ok(NativeOutput::ready(Value::Null));
    }

    gui.restart_poll(now);

    let read = gui.read_events();

    Ok(Box::pin(async move {
        read.await;

        let gui = output.gui();
        let Some(page_event) = gui.inbox().try_next() else {
            return NativeOutput::new(Value::Null);
        };

        gui.add_event(page_event);

        match gui.take_event(serial) {
            Some(event) => NativeOutput::with_vm(move |vm| GuiCall::create_event(vm, event)),
            None => NativeOutput::new(Value::Null),
        }
    }))
}
