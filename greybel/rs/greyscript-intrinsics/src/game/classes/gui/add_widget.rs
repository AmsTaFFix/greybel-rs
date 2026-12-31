use std::rc::Rc;

use greybel_interpreter::{NativeFuture, NativeOutput, Value, Vm, native};
use greybel_io::GuiWidget;

use super::GuiCall;
use crate::error::IntrinsicError;
use crate::game::client::gui::{GuiError, GuiState, ValueLimit, WidgetBehaviour, WidgetSpec};
use crate::game::client::object::{self, GameObject, Kind};

#[derive(Clone, Copy, Default)]
struct WidgetInput<'a> {
    text: Option<&'a Value>,
    items: Option<&'a Value>,
    value: Option<&'a Value>,
    rows: Option<&'a Value>,
}

impl GuiCall {
    /// Grey Hack `GuiIntrinsics.AddWidget` and `GreyInterpreter.AddGuiWidget`: the 65th add within a second sleeps.
    fn add_widget(
        vm: &mut Vm,
        this: &Value,
        id: &Value,
        (kind, method): (GuiWidget, &'static str),
        args: WidgetInput<'_>,
    ) -> Result<NativeFuture, IntrinsicError> {
        let Some(parent) = Self::find_serial(vm, this, method) else {
            return Ok(NativeOutput::ready(Value::Null));
        };
        let invalid = || IntrinsicError::InvalidArguments(method);
        let id = id
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(invalid)?;

        if ValueLimit::count_units(id) > GuiState::MAX_ID_LENGTH {
            return Err(GuiError::IdLength(method).into());
        }

        let text = match args.text.filter(|_| kind.has_text()) {
            Some(text) => {
                let text = text.as_str().ok_or_else(invalid)?;

                if ValueLimit::count_units(text) > GuiState::MAX_TEXT_LENGTH {
                    return Err(GuiError::TextLength(method).into());
                }

                Some(text.to_owned())
            }
            None => None,
        };
        let items = match args.items.filter(|_| kind.has_items()) {
            Some(items) => Some(Self::read_items(vm.heap(), items, method)?.ok_or_else(invalid)?),
            None => None,
        };
        let value = match args.value.filter(|_| kind.has_value()) {
            Some(value) => Some(kind.read_raw_value(value).ok_or_else(invalid)?),
            None => None,
        };
        let visible_rows = match args.rows.filter(|_| kind.has_rows()) {
            Some(rows) => ValueLimit::to_int(rows.as_number().ok_or_else(invalid)?),
            None => 0,
        };
        let Some(output) = Self::find_output(vm) else {
            return Ok(NativeOutput::ready(Value::Null));
        };
        let spec = WidgetSpec {
            kind,
            id: id.to_owned(),
            text,
            value,
            items,
            visible_rows,
        };
        let Some(serial) = output.gui().state().add_widget(parent, spec, method)? else {
            return Ok(NativeOutput::ready(Value::Null));
        };
        let clock = Rc::clone(vm.clock());
        let pause = output.gui().take_widget_pause(clock.now());
        let class = if kind.is_container() {
            Kind::Container
        } else {
            Kind::Widget
        };

        Ok(Box::pin(async move {
            if let Some(pause) = pause {
                clock.sleep(pause).await;
            }

            output.gui().record_widget(clock.now());

            NativeOutput::with_vm(move |vm| object::create(vm, class, GameObject::Gui(serial)))
        }))
    }
}

#[native(method)]
pub fn add_label(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default("")] text: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        text: Some(text),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::Label, "add_label"), args)
}

#[native(method)]
pub fn add_button(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default("")] text: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        text: Some(text),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::Button, "add_button"), args)
}

/// `isPassword` is checked before `self`.
#[native(method)]
pub fn add_input(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default("")] value: &Value,
    #[default(0)]
    #[name = "isPassword"]
    password: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let Some(password) = password.as_number() else {
        return Err(IntrinsicError::InvalidArguments("add_input"));
    };
    let kind = if password == 0.0 {
        GuiWidget::Input
    } else {
        GuiWidget::Password
    };
    let args = WidgetInput {
        value: Some(value),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (kind, "add_input"), args)
}

#[native(method)]
pub fn add_textarea(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default("")] value: &Value,
    #[default(5)] rows: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        value: Some(value),
        rows: Some(rows),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::TextArea, "add_textarea"), args)
}

#[native(method)]
pub fn add_checkbox(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default("")] text: &Value,
    #[default(0)] value: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        text: Some(text),
        value: Some(value),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::Checkbox, "add_checkbox"), args)
}

#[native(method)]
pub fn add_dropdown(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default([])] items: &Value,
    #[default(0)] value: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        items: Some(items),
        value: Some(value),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::Dropdown, "add_dropdown"), args)
}

#[native(method)]
pub fn add_list(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default([])] items: &Value,
    #[default(-1)] value: &Value,
    #[default(5)] rows: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        text: None,
        items: Some(items),
        value: Some(value),
        rows: Some(rows),
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::List, "add_list"), args)
}

#[native(method)]
pub fn add_progress(
    vm: &mut Vm,
    this: &Value,
    id: &Value,
    #[default(0)] value: &Value,
) -> Result<NativeFuture, IntrinsicError> {
    let args = WidgetInput {
        value: Some(value),
        ..WidgetInput::default()
    };

    GuiCall::add_widget(vm, this, id, (GuiWidget::Progress, "add_progress"), args)
}

#[native(method)]
pub fn add_row(vm: &mut Vm, this: &Value, id: &Value) -> Result<NativeFuture, IntrinsicError> {
    GuiCall::add_widget(
        vm,
        this,
        id,
        (GuiWidget::Row, "add_row"),
        WidgetInput::default(),
    )
}

#[native(method)]
pub fn add_column(vm: &mut Vm, this: &Value, id: &Value) -> Result<NativeFuture, IntrinsicError> {
    GuiCall::add_widget(
        vm,
        this,
        id,
        (GuiWidget::Column, "add_column"),
        WidgetInput::default(),
    )
}
