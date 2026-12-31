use greybel_interpreter::{PrintOptions, Value, Vm, native};

use crate::game::client::state::reset_custom_object;
use crate::game::game;

#[native]
pub fn exit(vm: &mut Vm, #[default("")] msg: &Value) {
    if !msg.is_null() {
        let message = vm.heap().display(msg).to_string();

        if !message.is_empty() {
            vm.stdout().print(&message, PrintOptions::default());
        }
    }

    if let Ok(game) = game(vm)
        && let Some(exit) = &game.terminal_exit
    {
        exit.set(true);
    }

    vm.exit();

    let _ = reset_custom_object(vm);
}
