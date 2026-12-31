use std::rc::Rc;

use greybel_interpreter::{Heap, Native, Value, Vm};
use greybel_io::GuiEventKind;

use crate::game::client::gui::{EventResult, GuiError, GuiState, ScriptValue, ValueLimit};
use crate::game::client::receiver::{self, find_method_receiver};
use crate::game::{Game, TerminalOutput};

mod add_widget;
mod close_window;
pub(crate) mod create_window;
mod get_value;
mod poll_event;
mod remove_widget;
mod set_color;
mod set_enabled;
mod set_items;
mod set_text;
mod set_value;
mod set_visible;
mod show_window;
mod wait_event;

macro_rules! container_methods {
    ($($extra:expr,)*) => {
        &[
            ("add_label", &add_widget::add_label::NATIVE),
            ("add_button", &add_widget::add_button::NATIVE),
            ("add_input", &add_widget::add_input::NATIVE),
            ("add_textarea", &add_widget::add_textarea::NATIVE),
            ("add_checkbox", &add_widget::add_checkbox::NATIVE),
            ("add_dropdown", &add_widget::add_dropdown::NATIVE),
            ("add_list", &add_widget::add_list::NATIVE),
            ("add_progress", &add_widget::add_progress::NATIVE),
            ("add_row", &add_widget::add_row::NATIVE),
            ("add_column", &add_widget::add_column::NATIVE),
            $($extra,)*
        ]
    };
}

/// `GreyInterpreter.WindowType`.
pub(crate) const WINDOW_METHODS: &[(&str, &Native)] = container_methods![
    ("show", &show_window::show_window::NATIVE),
    ("close", &close_window::close_window::NATIVE),
    ("wait_event", &wait_event::wait_event::NATIVE),
    ("poll_event", &poll_event::poll_event::NATIVE),
];

/// Grey Hack `GreyInterpreter.ContainerType`.
pub(crate) const CONTAINER_METHODS: &[(&str, &Native)] = container_methods![
    ("set_color", &set_color::set_color::NATIVE),
    ("set_visible", &set_visible::set_visible::NATIVE),
    ("remove", &remove_widget::remove_widget::NATIVE),
];

/// `GreyInterpreter.WidgetType`.
pub(crate) const WIDGET_METHODS: &[(&str, &Native)] = &[
    ("set_text", &set_text::set_text::NATIVE),
    ("set_value", &set_value::set_value::NATIVE),
    ("set_items", &set_items::set_items::NATIVE),
    ("set_enabled", &set_enabled::set_enabled::NATIVE),
    ("set_visible", &set_visible::set_visible::NATIVE),
    ("set_color", &set_color::set_color::NATIVE),
    ("get_value", &get_value::get_value::NATIVE),
    ("remove", &remove_widget::remove_widget::NATIVE),
];

struct GuiCall;

impl GuiCall {
    /// `TAC.Context.GetVar("self", method)`: `self` is a script-GUI object whose class has `method`.
    fn find_serial(vm: &Vm, this: &Value, method: &str) -> Option<u64> {
        find_method_receiver::<receiver::Gui>(vm, this, method).copied()
    }

    fn find_output(vm: &Vm) -> Option<Rc<TerminalOutput>> {
        let output = Rc::clone(&vm.host_data::<Game>()?.output);

        output.end_slice_if_due();

        Some(output)
    }

    /// `Intrinsic.Result.True` on success, else `null`.
    fn to_result(is_success: bool) -> Value {
        if is_success {
            Value::from(1.0)
        } else {
            Value::Null
        }
    }

    /// Grey Hack `GuiIntrinsics.Items`: `Ok(None)` means invalid arguments; validate count before elements in order.
    fn read_items(
        heap: &Heap,
        value: &Value,
        method: &'static str,
    ) -> Result<Option<Vec<String>>, GuiError> {
        let Value::List(list) = value else {
            return Ok(None);
        };
        let values = list.items(heap);

        if values.len() > GuiState::MAX_ITEMS {
            return Err(GuiError::ItemCount(method));
        }

        let mut items = Vec::with_capacity(values.len());

        for value in values {
            let Some(item) = value.as_str() else {
                return Ok(None);
            };

            if ValueLimit::count_units(item) > GuiState::MAX_ITEM_LENGTH {
                return Err(GuiError::ItemLength(method));
            }

            items.push(item.to_owned());
        }

        Ok(Some(items))
    }

    fn to_value(value: ScriptValue) -> Value {
        match value {
            ScriptValue::Text(text) => Value::from(text),
            ScriptValue::Number(number) => Value::from(number),
        }
    }

    fn create_event(vm: &mut Vm, event: EventResult) -> Value {
        let heap = vm.heap_mut();
        let values = event
            .values
            .into_iter()
            .map(|(id, value)| (Value::from(id), Self::to_value(value)))
            .collect::<Vec<_>>();
        let values = heap.add_map_from(values);
        let kind = match event.kind {
            GuiEventKind::Click => "click",
            GuiEventKind::Close => "close",
            GuiEventKind::Submit => "submit",
            GuiEventKind::Change => "change",
        };
        let id = event.id.map_or(Value::Null, Value::from);
        let map = heap.add_map_from([
            (Value::from("type"), Value::from(kind)),
            (Value::from("id"), id),
            (Value::from("values"), Value::Map(values)),
        ]);

        Value::Map(map)
    }
}
