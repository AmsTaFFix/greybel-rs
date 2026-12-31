use std::rc::Rc;

use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};
use greyhack_behaviour::path;

use super::GuiCall;
use crate::error::IntrinsicError;
use crate::game::client::gui::{GuiError, ValueLimit};
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::object::{self, GameObject, Kind};
use crate::game::game;

const MAX_TITLE_LENGTH: i64 = 64;

/// Grey Hack rate limit: one window creation per second.
#[native]
pub fn create_window(
    vm: &mut Vm,
    title: &Value,
    #[default(400)] width: &Value,
    #[default(300)] height: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let Some(output) = GuiCall::find_output(vm) else {
        return Ok(NativeOutput::ready(Value::Null));
    };

    LoginEncryption::deny_in(vm, "create_window")?;

    let (Some(title), Some(width), Some(height)) =
        (title.as_str(), width.as_number(), height.as_number())
    else {
        return Err(IntrinsicError::InvalidArguments("create_window"));
    };

    if ValueLimit::count_units(title) > MAX_TITLE_LENGTH {
        return Err(GuiError::TitleLength.into());
    }

    let game = game(vm)?;
    let program = path::file_name(&game.session.program_path).to_owned();
    let depth = game.launches.borrow().len();
    let size = (ValueLimit::to_int(width), ValueLimit::to_int(height));
    let serial = output
        .gui()
        .state()
        .create_window(title.to_owned(), size, program, depth)?;
    let clock = Rc::clone(vm.clock());
    let pause = output.gui().find_create_pause(clock.now());

    Ok(Box::pin(async move {
        if let Some(pause) = pause {
            clock.sleep(pause).await;
        }

        output.gui().restart_create(clock.now());

        NativeOutput::with_vm(move |vm| object::create(vm, Kind::Window, GameObject::Gui(serial)))
    }))
}
