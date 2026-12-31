use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};

use greybel_interpreter::Value;
use greybel_io::{GuiEvent, GuiEventDrop, GuiEventKind, GuiOp, GuiWidget};
use mono_dictionary::Dictionary;
use mono_number::NumberStyles;

use super::error::GuiError;
use super::widget::{ValueLimit, WidgetBehaviour};

/// Grey Hack `ScriptGui.GuiState`.
///
/// Script object serials identify windows and widgets, as map references do in the game: a removed widget's object
/// stays unknown after another widget takes its id.
#[derive(Default)]
pub(crate) struct GuiState {
    window: Option<Window>,
    op_queue: Vec<GuiOpEntry>,
    last_window_id: u32,
    flush_count: u32,
    last_serial: u64,
    last_op: u64,
}

struct Window {
    serial: u64,
    id: u32,
    depth: usize,
    create_flush: u32,
    is_visible: bool,
    input_count: usize,
    input_text: i64,
    list_rows: i64,
    text_length: i64,
    widgets: Dictionary<String, Widget>,
    serials: HashMap<u64, String>,
    events: VecDeque<GuiEvent>,
}

struct Widget {
    id: String,
    kind: GuiWidget,
    serial: u64,
    parent: Option<String>,
    value: Option<String>,
    item_count: usize,
    text_length: i64,
    items_length: i64,
    is_disabled: bool,
    is_hidden: bool,
    op_key: Option<u64>,
    op_flush: u32,
}

/// `Dictionary::remove_at` stores a default at the vacated index.
impl Default for Widget {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: GuiWidget::Label,
            serial: 0,
            parent: None,
            value: None,
            item_count: 0,
            text_length: 0,
            items_length: 0,
            is_disabled: false,
            is_hidden: false,
            op_key: None,
            op_flush: 0,
        }
    }
}

struct GuiOpEntry {
    key: u64,
    op: GuiOp,
}

/// Grey Hack `GuiState.AddWidget` arguments.
pub(crate) struct WidgetSpec {
    pub(crate) kind: GuiWidget,
    pub(crate) id: String,
    pub(crate) text: Option<String>,
    pub(crate) value: Option<String>,
    pub(crate) items: Option<Vec<String>>,
    pub(crate) visible_rows: i32,
}

/// Grey Hack `GuiState.ScriptValue`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ScriptValue {
    Text(String),
    Number(f64),
}

/// Grey Hack `TakeEvent` result before heap conversion.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EventResult {
    pub(crate) window: u32,
    pub(crate) kind: GuiEventKind,
    pub(crate) id: Option<String>,
    pub(crate) values: Vec<(String, ScriptValue)>,
}

impl EventResult {
    /// The `values` map in GreyScript notation, such as `{"user": "bob", "remember": 1}`.
    pub(crate) fn format_values(&self) -> String {
        let entries: Vec<String> = self
            .values
            .iter()
            .map(|(id, value)| match value {
                ScriptValue::Text(text) => format!("{id:?}: {text:?}"),
                ScriptValue::Number(number) if number.fract() == 0.0 && number.abs() < 1e15 => {
                    format!("{id:?}: {number:.0}")
                }
                ScriptValue::Number(number) => format!("{id:?}: {number}"),
            })
            .collect();

        format!("{{{}}}", entries.join(", "))
    }
}

impl GuiState {
    pub(crate) const EVENT_QUEUE_LIMIT: usize = 16;
    const HEIGHT: (i32, i32) = (120, 1000);
    pub(crate) const MAX_ID_LENGTH: i64 = 32;
    pub(crate) const MAX_INPUTS: usize = 32;
    pub(crate) const MAX_INPUT_TEXT: i64 = 8192;
    pub(crate) const MAX_ITEMS: usize = 100;
    pub(crate) const MAX_ITEM_LENGTH: i64 = 64;
    pub(crate) const MAX_LIST_ROWS: i64 = 400;
    pub(crate) const MAX_TEXT_LENGTH: i64 = 4000;
    pub(crate) const MAX_WIDGETS: usize = 64;
    pub(crate) const MAX_WINDOW_TEXT: i64 = 12000;
    const VISIBLE_ROWS: (i32, i32) = (3, 20);
    const WIDTH: (i32, i32) = (200, 1600);

    fn hash_id(id: &str) -> u64 {
        let mut hasher = DefaultHasher::new();

        id.hash(&mut hasher);

        hasher.finish()
    }

    fn next_serial(&mut self) -> u64 {
        self.last_serial += 1;

        self.last_serial
    }

    fn push_op(&mut self, op: GuiOp) -> u64 {
        self.last_op += 1;
        self.op_queue.push(GuiOpEntry {
            key: self.last_op,
            op,
        });

        self.last_op
    }

    fn find_op(&mut self, key: u64) -> Option<&mut GuiOp> {
        self.op_queue
            .iter_mut()
            .find(|entry| entry.key == key)
            .map(|entry| &mut entry.op)
    }

    /// Grey Hack `CreateWindow`.
    pub(crate) fn create_window(
        &mut self,
        title: String,
        size: (i32, i32),
        program: String,
        depth: usize,
    ) -> Result<u64, GuiError> {
        if self.window.is_some() {
            return Err(GuiError::WindowOpen);
        }

        self.last_window_id += 1;

        let serial = self.next_serial();
        let id = self.last_window_id;

        self.window = Some(Window {
            serial,
            id,
            depth,
            create_flush: self.flush_count,
            is_visible: false,
            input_count: 0,
            input_text: 0,
            list_rows: 0,
            text_length: 0,
            widgets: Dictionary::new(),
            serials: HashMap::new(),
            events: VecDeque::new(),
        });
        self.push_op(GuiOp::CreateWindow {
            window: id,
            title,
            program,
            width: Self::clamp(size.0, Self::WIDTH),
            height: Self::clamp(size.1, Self::HEIGHT),
        });

        Ok(serial)
    }

    fn clamp(value: i32, (min, max): (i32, i32)) -> u32 {
        value.clamp(min, max).unsigned_abs()
    }

    #[must_use]
    pub(crate) fn has_window(&self, serial: u64) -> bool {
        self.window
            .as_ref()
            .is_some_and(|window| window.serial == serial)
    }

    fn find_index(window: &Window, serial: u64) -> Option<usize> {
        let id = window.serials.get(&serial)?;

        window.widgets.find(Self::hash_id(id), |key| key == id)
    }

    fn find_id_index(window: &Window, id: &str) -> Option<usize> {
        window.widgets.find(Self::hash_id(id), |key| key == id)
    }

    fn widget(window: &Window, index: usize) -> &Widget {
        window
            .widgets
            .get_at(index)
            .map(|(_, widget)| widget)
            .expect("a widget index is valid")
    }

    fn widget_mut(window: &mut Window, index: usize) -> &mut Widget {
        window
            .widgets
            .get_at_mut(index)
            .map(|(_, widget)| widget)
            .expect("a widget index is valid")
    }

    fn reserve_text(
        window: &mut Window,
        old: i64,
        new: i64,
        method: &'static str,
    ) -> Result<(), GuiError> {
        if window.text_length - old + new > Self::MAX_WINDOW_TEXT {
            return Err(GuiError::WindowText(method));
        }

        window.text_length += new - old;

        Ok(())
    }

    fn reserve_rows(
        window: &mut Window,
        kind: GuiWidget,
        old: usize,
        new: usize,
        method: &'static str,
    ) -> Result<(), GuiError> {
        if kind != GuiWidget::List {
            return Ok(());
        }

        let (old, new) = (Self::to_i64(old), Self::to_i64(new));

        if window.list_rows - old + new > Self::MAX_LIST_ROWS {
            return Err(GuiError::ListRows(method));
        }

        window.list_rows += new - old;

        Ok(())
    }

    fn to_i64(count: usize) -> i64 {
        i64::try_from(count).unwrap_or(i64::MAX)
    }

    fn measure_items(items: Option<&[String]>) -> i64 {
        items.map_or(0, |items| {
            items.iter().map(|item| ValueLimit::count_units(item)).sum()
        })
    }

    /// Grey Hack `AddWidget`; failed reservations are not rolled back.
    pub(crate) fn add_widget(
        &mut self,
        parent: u64,
        spec: WidgetSpec,
        method: &'static str,
    ) -> Result<Option<u64>, GuiError> {
        let flush_count = self.flush_count;
        let serial = self.last_serial + 1;
        let Some(window) = self.window.as_mut() else {
            return Ok(None);
        };
        let parent = if window.serial == parent {
            None
        } else {
            match Self::find_index(window, parent) {
                Some(index) if Self::widget(window, index).kind.is_container() => {
                    Some(Self::widget(window, index).id.clone())
                }
                _ => return Ok(None),
            }
        };

        if Self::find_id_index(window, &spec.id).is_some() {
            return Err(GuiError::IdInUse(method, spec.id));
        }

        if window.widgets.len() >= Self::MAX_WIDGETS {
            return Err(GuiError::WidgetCount(method));
        }

        let reports_value = spec.kind.reports_value();

        if reports_value && window.input_count >= Self::MAX_INPUTS {
            return Err(GuiError::InputCount(method));
        }

        let capacity = spec.kind.text_capacity();

        if window.input_text + capacity > Self::MAX_INPUT_TEXT {
            return Err(GuiError::InputText(method));
        }

        let item_count = spec.items.as_ref().map_or(0, Vec::len);

        if let Some(value) = &spec.value
            && !spec.kind.is_valid_value(item_count, value)
        {
            return Err(GuiError::InvalidValue(method));
        }

        let text_length = spec.text.as_deref().map_or(0, ValueLimit::count_units);

        Self::reserve_text(window, 0, text_length, method)?;
        Self::reserve_rows(window, spec.kind, 0, item_count, method)?;

        let items_length = Self::measure_items(spec.items.as_deref());

        Self::reserve_text(window, 0, items_length, method)?;

        let rows = spec
            .kind
            .has_rows()
            .then(|| Self::clamp(spec.visible_rows, Self::VISIBLE_ROWS));
        let op = GuiOp::AddWidget {
            window: window.id,
            id: spec.id.clone(),
            widget: spec.kind,
            parent: parent.clone(),
            text: spec.text,
            value: spec.value.clone(),
            items: spec.items,
            rows,
            enabled: None,
            visible: None,
            color: None,
        };
        let widget = Widget {
            id: spec.id.clone(),
            kind: spec.kind,
            serial,
            parent,
            value: spec.value,
            item_count,
            text_length,
            items_length,
            is_disabled: false,
            is_hidden: false,
            op_key: None,
            op_flush: flush_count,
        };

        window
            .widgets
            .insert_unique(Self::hash_id(&spec.id), spec.id.clone(), widget);

        if reports_value {
            window.input_count += 1;
        }

        window.input_text += capacity;
        window.serials.insert(serial, spec.id.clone());
        self.last_serial = serial;

        let key = self.push_op(op);
        let window = self.window.as_mut().expect("the window is open");
        let index = Self::find_id_index(window, &spec.id).expect("the widget was added");

        Self::widget_mut(window, index).op_key = Some(key);

        Ok(Some(serial))
    }

    /// Grey Hack `RemoveWidget`; reservation refunds include descendants.
    pub(crate) fn remove_widget(&mut self, serial: u64) -> bool {
        let flush_count = self.flush_count;
        let Some(window) = self.window.as_ref() else {
            return false;
        };
        let Some(index) = Self::find_index(window, serial) else {
            return false;
        };
        let widget = Self::widget(window, index);
        let window_id = window.id;
        let is_current_add = widget.op_flush == flush_count
            && widget
                .op_key
                .and_then(|key| {
                    self.op_queue
                        .iter()
                        .find(|entry| entry.key == key)
                        .map(|entry| matches!(entry.op, GuiOp::AddWidget { .. }))
                })
                .unwrap_or(false);

        if !is_current_add {
            let id = widget.id.clone();

            self.push_op(GuiOp::RemoveWidget {
                window: window_id,
                id,
            });
        }

        let window = self.window.as_mut().expect("the window is open");
        let mut removal = vec![Self::widget(window, index).id.clone()];
        let mut removal_index = 0;

        while removal_index < removal.len() {
            let parent = removal[removal_index].clone();

            removal.extend(
                window
                    .widgets
                    .values()
                    .filter(|widget| widget.parent.as_deref() == Some(parent.as_str()))
                    .map(|widget| widget.id.clone()),
            );
            removal_index += 1;
        }

        let mut stale_op_keys = Vec::new();

        for id in removal {
            let index = Self::find_id_index(window, &id).expect("a listed widget exists");
            let (_, widget) = window
                .widgets
                .remove_at(index)
                .expect("a widget index is valid");

            if widget.op_flush == flush_count
                && let Some(key) = widget.op_key
            {
                stale_op_keys.push(key);
            }

            window.serials.remove(&widget.serial);
            window.text_length -= widget.text_length + widget.items_length;

            if widget.kind == GuiWidget::List {
                window.list_rows -= Self::to_i64(widget.item_count);
            }

            if widget.kind.reports_value() {
                window.input_count -= 1;
            }

            window.input_text -= widget.kind.text_capacity();
        }

        self.op_queue
            .retain(|entry| !stale_op_keys.contains(&entry.key));

        true
    }

    /// Grey Hack `PendingOp`: reuse this flush's operation or queue `SetWidget`.
    fn widget_op(&mut self, index: usize) -> &mut GuiOp {
        let flush_count = self.flush_count;
        let window = self.window.as_mut().expect("the window is open");
        let window_id = window.id;
        let widget = Self::widget_mut(window, index);
        let current = widget.op_key.filter(|_| widget.op_flush == flush_count);
        let key = match current {
            Some(key) => key,
            None => {
                let id = widget.id.clone();

                self.last_op += 1;

                let key = self.last_op;
                let window = self.window.as_mut().expect("the window is open");
                let widget = Self::widget_mut(window, index);

                widget.op_key = Some(key);
                widget.op_flush = flush_count;
                self.op_queue.push(GuiOpEntry {
                    key,
                    op: GuiOp::SetWidget {
                        window: window_id,
                        id,
                        text: None,
                        value: None,
                        items: None,
                        enabled: None,
                        visible: None,
                        color: None,
                    },
                });

                key
            }
        };

        self.find_op(key).expect("a widget's pending op is queued")
    }

    fn find_widget_index(&self, serial: u64) -> Option<usize> {
        Self::find_index(self.window.as_ref()?, serial)
    }

    fn widget_at(&self, index: usize) -> &Widget {
        Self::widget(self.window.as_ref().expect("the window is open"), index)
    }

    fn widget_at_mut(&mut self, index: usize) -> &mut Widget {
        Self::widget_mut(self.window.as_mut().expect("the window is open"), index)
    }

    /// Grey Hack `SetText`.
    pub(crate) fn set_text(&mut self, serial: u64, text: String) -> Result<bool, GuiError> {
        let Some(index) = self.find_widget_index(serial) else {
            return Ok(false);
        };
        let widget = self.widget_at(index);

        if !widget.kind.has_text() {
            return Err(GuiError::NoText);
        }

        let (old, new) = (widget.text_length, ValueLimit::count_units(&text));

        Self::reserve_text(
            self.window.as_mut().expect("the window is open"),
            old,
            new,
            "set_text",
        )?;
        self.widget_at_mut(index).text_length = new;

        match self.widget_op(index) {
            GuiOp::AddWidget { text: field, .. } | GuiOp::SetWidget { text: field, .. } => {
                *field = Some(text);
            }
            _ => {}
        }

        Ok(true)
    }

    /// Grey Hack `SetValue`: wrong types and out-of-range values both produce `invalid value`.
    pub(crate) fn set_value(&mut self, serial: u64, value: &Value) -> Result<bool, GuiError> {
        let Some(index) = self.find_widget_index(serial) else {
            return Ok(false);
        };
        let widget = self.widget_at(index);

        if !widget.kind.has_value() {
            return Err(GuiError::NoValue);
        }

        let Some(value) = widget
            .kind
            .read_raw_value(value)
            .filter(|value| widget.kind.is_valid_value(widget.item_count, value))
        else {
            return Err(GuiError::InvalidValue("set_value"));
        };

        self.widget_at_mut(index).value = Some(value.clone());
        Self::write_value(self.widget_op(index), value);

        Ok(true)
    }

    fn write_value(op: &mut GuiOp, value: String) {
        match op {
            GuiOp::AddWidget { value: field, .. } | GuiOp::SetWidget { value: field, .. } => {
                *field = Some(value);
            }
            _ => {}
        }
    }

    /// Grey Hack `SetItems`: reserve rows before text; a text failure does not refund the rows.
    pub(crate) fn set_items(&mut self, serial: u64, items: Vec<String>) -> Result<bool, GuiError> {
        let Some(index) = self.find_widget_index(serial) else {
            return Ok(false);
        };
        let widget = self.widget_at(index);
        let (kind, item_count, items_length) =
            (widget.kind, widget.item_count, widget.items_length);

        if !kind.has_items() {
            return Err(GuiError::NoItems);
        }

        let window = self.window.as_mut().expect("the window is open");
        let length = Self::measure_items(Some(&items));

        Self::reserve_rows(window, kind, item_count, items.len(), "set_items")?;
        Self::reserve_text(window, items_length, length, "set_items")?;

        let value = if kind == GuiWidget::Dropdown {
            "0"
        } else {
            "-1"
        }
        .to_owned();
        let widget = self.widget_at_mut(index);

        widget.items_length = length;
        widget.item_count = items.len();
        widget.value = Some(value.clone());

        let op = self.widget_op(index);

        match op {
            GuiOp::AddWidget { items: field, .. } | GuiOp::SetWidget { items: field, .. } => {
                *field = Some(items);
            }
            _ => {}
        }

        Self::write_value(op, value);

        Ok(true)
    }

    /// Grey Hack `SetEnabled`.
    pub(crate) fn enable(&mut self, serial: u64, is_enabled: bool) -> Result<bool, GuiError> {
        let Some(index) = self.find_widget_index(serial) else {
            return Ok(false);
        };

        if !self.widget_at(index).kind.is_interactive() {
            return Err(GuiError::NotInteractive);
        }

        self.widget_at_mut(index).is_disabled = !is_enabled;

        match self.widget_op(index) {
            GuiOp::AddWidget { enabled, .. } | GuiOp::SetWidget { enabled, .. } => {
                *enabled = Some(is_enabled);
            }
            _ => {}
        }

        Ok(true)
    }

    /// Grey Hack `SetVisible` applies to widgets and containers.
    pub(crate) fn set_visible(&mut self, serial: u64, is_visible: bool) -> bool {
        let Some(index) = self.find_widget_index(serial) else {
            return false;
        };

        self.widget_at_mut(index).is_hidden = !is_visible;

        match self.widget_op(index) {
            GuiOp::AddWidget { visible, .. } | GuiOp::SetWidget { visible, .. } => {
                *visible = Some(is_visible);
            }
            _ => {}
        }

        true
    }

    /// Grey Hack `SetColor`: `#` followed by six hex digits.
    pub(crate) fn set_color(&mut self, serial: u64, color: String) -> Result<bool, GuiError> {
        let Some(index) = self.find_widget_index(serial) else {
            return Ok(false);
        };

        if !self.widget_at(index).kind.has_color() {
            return Err(GuiError::NoColor);
        }

        let is_valid = color.encode_utf16().count() == 7
            && color.starts_with('#')
            && color[1..].chars().all(|char| char.is_ascii_hexdigit());

        if !is_valid {
            return Err(GuiError::InvalidColor);
        }

        match self.widget_op(index) {
            GuiOp::AddWidget { color: field, .. } | GuiOp::SetWidget { color: field, .. } => {
                *field = Some(color);
            }
            _ => {}
        }

        Ok(true)
    }

    /// Grey Hack `GetValue`.
    #[must_use]
    pub(crate) fn find_value(&self, serial: u64) -> Option<ScriptValue> {
        let widget = self.widget_at(self.find_widget_index(serial)?);

        widget
            .value
            .as_deref()
            .map(|value| Self::to_script_value(widget.kind, value))
    }

    fn to_script_value(kind: GuiWidget, value: &str) -> ScriptValue {
        if kind.is_text_value() {
            return ScriptValue::Text(value.to_owned());
        }

        let styles = NumberStyles::FLOAT | NumberStyles::ALLOW_THOUSANDS;

        ScriptValue::Number(mono_number::parse_f64(value, styles).unwrap_or_default())
    }

    fn read_values(window: &Window) -> Vec<(String, ScriptValue)> {
        window
            .widgets
            .values()
            .filter(|widget| widget.kind.reports_value())
            .map(|widget| {
                let value = widget.value.as_deref().unwrap_or_default();

                (widget.id.clone(), Self::to_script_value(widget.kind, value))
            })
            .collect()
    }

    /// Grey Hack `ShowWindow` queues the operation once.
    pub(crate) fn show_window(&mut self, serial: u64) -> bool {
        let Some(window) = self
            .window
            .as_mut()
            .filter(|window| window.serial == serial)
        else {
            return false;
        };

        if !window.is_visible {
            window.is_visible = true;

            let id = window.id;

            self.push_op(GuiOp::ShowWindow { window: id });
        }

        true
    }

    /// Grey Hack `CloseWindow`: discard queued ops; send the close only for a flushed window.
    pub(crate) fn close_window(&mut self, serial: u64) -> bool {
        if !self.has_window(serial) {
            return false;
        }

        let window = self.remove_window();

        if window.create_flush != self.flush_count {
            self.push_op(GuiOp::CloseWindow { window: window.id });
        }

        true
    }

    fn remove_window(&mut self) -> Window {
        let window = self.window.take().expect("the window is open");

        self.op_queue
            .retain(|entry| Self::find_window_id(&entry.op) != window.id);

        window
    }

    fn find_window_id(op: &GuiOp) -> u32 {
        match op {
            GuiOp::CreateWindow { window, .. }
            | GuiOp::AddWidget { window, .. }
            | GuiOp::SetWidget { window, .. }
            | GuiOp::ShowWindow { window }
            | GuiOp::CloseWindow { window }
            | GuiOp::RemoveWidget { window, .. } => *window,
        }
    }

    /// Grey Hack `CloseWindowAbove`: close windows deeper than `depth`; `None` closes at any depth.
    pub(crate) fn close_window_above(&mut self, depth: Option<usize>) {
        let Some(window) = &self.window else {
            return;
        };

        if depth.is_none_or(|depth| window.depth > depth) {
            let serial = window.serial;

            self.close_window(serial);
        }
    }

    #[must_use]
    pub(crate) fn has_ops(&self) -> bool {
        !self.op_queue.is_empty()
    }

    /// Grey Hack `TakePendingOps`: `None` for an empty queue; otherwise advance the flush.
    pub(crate) fn take_ops(&mut self) -> Option<Vec<GuiOp>> {
        if self.op_queue.is_empty() {
            return None;
        }

        self.flush_count += 1;

        Some(
            std::mem::take(&mut self.op_queue)
                .into_iter()
                .map(|entry| entry.op)
                .collect(),
        )
    }

    fn is_hidden(window: &Window, index: usize) -> bool {
        let mut widget = Self::widget(window, index);

        while !widget.is_hidden {
            let Some(parent) = &widget.parent else {
                return false;
            };
            let index = Self::find_id_index(window, parent).expect("a widget's parent exists");

            widget = Self::widget(window, index);
        }

        true
    }

    /// Grey Hack `AddEvent`.
    pub(crate) fn add_event(&mut self, event: GuiEvent) -> Result<(), GuiEventDrop> {
        let Some(window) = self.window.as_mut() else {
            return Err(GuiEventDrop::NoWindow);
        };

        if event.window != window.id {
            return Err(GuiEventDrop::OtherWindow);
        }

        if !window.is_visible {
            return Err(GuiEventDrop::InvisibleWindow);
        }

        if window.events.len() >= Self::EVENT_QUEUE_LIMIT {
            return Err(GuiEventDrop::FullQueue);
        }

        let index = event
            .id
            .as_deref()
            .and_then(|id| Self::find_id_index(window, id));

        if let Some(index) = index {
            let widget = Self::widget(window, index);

            if widget.is_disabled {
                return Err(GuiEventDrop::InactiveWidget);
            }

            if Self::is_hidden(window, index) {
                return Err(GuiEventDrop::InvisibleWidget);
            }
        }

        let kind = index.map(|index| Self::widget(window, index).kind);
        let is_event_valid = match event.kind {
            GuiEventKind::Click => kind == Some(GuiWidget::Button),
            GuiEventKind::Submit => kind.is_some_and(WidgetBehaviour::is_single_line),
            GuiEventKind::Change => {
                kind.is_some_and(|kind| kind == GuiWidget::Checkbox || kind.has_items())
            }
            GuiEventKind::Close => true,
        };

        match (is_event_valid, kind) {
            (true, _) => {
                window.events.push_back(event);

                Ok(())
            }
            (false, None) => Err(GuiEventDrop::UnknownWidget),
            (false, Some(_)) => Err(GuiEventDrop::WrongWidget),
        }
    }

    /// Grey Hack `TakeEvent`: apply valid event values; remove the window on `close` without an op.
    pub(crate) fn take_event(&mut self, serial: u64) -> Option<EventResult> {
        let window = self
            .window
            .as_mut()
            .filter(|window| window.serial == serial)?;
        let event = window.events.pop_front()?;

        for (id, value) in &event.values {
            if let Some(index) = Self::find_id_index(window, id) {
                let widget = Self::widget_mut(window, index);

                if widget.kind.reports_value()
                    && widget.kind.is_valid_value(widget.item_count, value)
                {
                    widget.value = Some(value.clone());
                }
            }
        }

        let is_close = event.kind == GuiEventKind::Close;
        let result = EventResult {
            window: window.id,
            kind: event.kind,
            id: if is_close { None } else { event.id },
            values: Self::read_values(window),
        };

        if is_close {
            self.remove_window();
        }

        Some(result)
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;
