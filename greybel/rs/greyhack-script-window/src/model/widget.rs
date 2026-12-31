use mono_number::NumberStyles;

use crate::censor::Censor;
use crate::error::ApplyError;
use crate::model::{GuiOp, GuiWidgetType};
use crate::style::Rgba;

pub(crate) type NodeId = usize;

/// One instantiated widget prefab with the state its `ScriptWidget` components store.
#[derive(Debug, Clone)]
pub struct Widget {
    pub(crate) id: String,
    pub(crate) kind: GuiWidgetType,
    pub(crate) parent: Option<NodeId>,
    pub(crate) children: Vec<NodeId>,
    pub(crate) is_absent: bool,
    /// `label.text`, censored.
    pub(crate) text: String,
    /// Dropdown options or list item texts, censored.
    pub(crate) items: Vec<String>,
    /// `input.text`.
    pub(crate) input: String,
    pub(crate) is_on: bool,
    /// `TMP_Dropdown.value`.
    pub(crate) option: i32,
    /// Each list item toggle's `isOn`.
    pub(crate) item_states: Vec<bool>,
    pub(crate) progress: f32,
    /// `gameObject.activeSelf`.
    pub(crate) is_active: bool,
    /// `CanvasGroup.interactable`.
    pub(crate) is_interactable: bool,
    /// `CanvasGroup.alpha`.
    pub(crate) alpha: f32,
    /// The rows of the last `SetVisibleRows` of a list, which sets the height.
    pub(crate) list_rows: Option<i32>,
    /// The sum of `rows - 1` of every `SetVisibleRows` of an input field, which adds to the height each time.
    pub(crate) extra_lines: i32,
    /// The enabled `background` image's colour of a row or column; it also pads the group by 8 and 6.
    pub(crate) background: Option<Rgba>,
    /// The progress bar's fill colour.
    pub(crate) fill: Option<Rgba>,
    /// The colour `set_color` gave the focus's `ColorBlock`; the focus is tagged `IgnoreTheme`.
    pub(crate) focus_color: Option<Rgba>,
    pub(crate) theme: WidgetTheme,
    /// A list's scroll as a share of its range, 0 at the top; a text field's text scroll in window units.
    pub(crate) scroll: f32,
}

impl Widget {
    pub(crate) fn new(id: &str, kind: GuiWidgetType, parent: Option<NodeId>) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            parent,
            children: Vec::new(),
            is_absent: false,
            text: String::new(),
            items: Vec::new(),
            input: String::new(),
            is_on: false,
            option: 0,
            item_states: Vec::new(),
            progress: 0.0,
            is_active: true,
            is_interactable: true,
            alpha: 1.0,
            list_rows: None,
            extra_lines: 0,
            background: None,
            fill: None,
            focus_color: None,
            theme: WidgetTheme::default(),
            scroll: if kind == GuiWidgetType::List {
                1.0
            } else {
                0.0
            },
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub const fn kind(&self) -> GuiWidgetType {
        self.kind
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn items(&self) -> &[String] {
        &self.items
    }

    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.is_active
    }

    #[must_use]
    pub const fn is_interactable(&self) -> bool {
        self.is_interactable
    }

    /// `ScriptWidget.GetValue`.
    #[must_use]
    pub fn value(&self) -> Option<String> {
        match self.kind {
            GuiWidgetType::Input | GuiWidgetType::Password | GuiWidgetType::TextArea => {
                Some(self.input.clone())
            }
            GuiWidgetType::Checkbox => Some(if self.is_on { "1" } else { "0" }.to_owned()),
            GuiWidgetType::Dropdown => Some(self.option.to_string()),
            GuiWidgetType::List => Some(self.selection_index().to_string()),
            _ => None,
        }
    }

    /// `listItems.FindIndex(item => item.isOn)`.
    #[must_use]
    pub fn selection_index(&self) -> i32 {
        self.item_states
            .iter()
            .position(|&is_on| is_on)
            .map_or(-1, |index| i32::try_from(index).unwrap_or(i32::MAX))
    }

    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.progress
    }

    #[must_use]
    pub const fn option(&self) -> i32 {
        self.option
    }

    #[must_use]
    pub const fn is_on(&self) -> bool {
        self.is_on
    }

    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// `ScriptWidget.Apply`, in its order: rows, text, items, value, enabled, color, visible.
    pub(crate) fn apply(&mut self, op: &GuiOp, censor: Censor) -> Result<WidgetChange, ApplyError> {
        let mut change = WidgetChange::default();

        if op.rows > 0 {
            self.set_visible_rows(op.rows)?;
        }

        if let Some(text) = &op.text {
            if !self.kind.has_label() {
                return Err(self.fail("has no label"));
            }

            self.text = censor.apply(text);
        }

        if let Some(items) = &op.items {
            self.set_items(items.iter().map(|item| censor.apply(item)).collect())?;
        }

        if let Some(value) = &op.value {
            self.set_value(value)?;
        }

        if let Some(is_enabled) = op.enabled {
            change.focus_release |= !is_enabled;

            if !self.kind.has_group() {
                return Err(self.fail("has no canvas group to disable"));
            }

            self.is_interactable = is_enabled;
            if self.kind.has_label() {
                self.alpha = if is_enabled { 1.0 } else { 0.5 };
            }
        }

        if let Some(color) = &op.color {
            self.set_color(color)?;
        }

        if let Some(visible) = op.visible {
            change.focus_release |= !visible;
            self.is_active = visible;
        }

        Ok(change)
    }

    fn set_visible_rows(&mut self, rows: i32) -> Result<(), ApplyError> {
        match self.kind {
            GuiWidgetType::List => self.list_rows = Some(rows),
            kind if kind.has_input() => self.extra_lines += rows - 1,
            _ => return Err(self.fail("has no rows")),
        }

        Ok(())
    }

    /// A dropdown's `ClearOptions` sets its value to 0; a list retains the states of its remaining items and adds items
    /// that are off.
    fn set_items(&mut self, items: Vec<String>) -> Result<(), ApplyError> {
        match self.kind {
            GuiWidgetType::Dropdown => self.option = 0,
            GuiWidgetType::List => self.item_states.resize(items.len(), false),
            _ => return Err(self.fail("has no items")),
        }

        self.items = items;

        Ok(())
    }

    fn set_value(&mut self, value: &str) -> Result<(), ApplyError> {
        match self.kind {
            kind if kind.has_input() => value.clone_into(&mut self.input),
            GuiWidgetType::Checkbox => self.is_on = value == "1",
            GuiWidgetType::Dropdown => {
                let option = self.parse_index(value)?;

                if option != self.option && !self.items.is_empty() {
                    self.option = option.clamp(0, self.item_count() - 1);
                }
            }
            GuiWidgetType::Progress => {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "float.Parse gives a single-precision float"
                )]
                let progress = mono_number::parse_f64(
                    value,
                    NumberStyles::FLOAT | NumberStyles::ALLOW_THOUSANDS,
                )
                .ok_or_else(|| self.fail(&format!("can't parse {value}")))?
                    as f32;

                self.progress = if progress.is_nan() {
                    0.0
                } else {
                    progress.clamp(0.0, 1.0)
                };
            }
            _ => {
                let index = self.parse_index(value)?;

                for (item, is_on) in self.item_states.iter_mut().enumerate() {
                    *is_on = i32::try_from(item).is_ok_and(|item| item == index);
                }
            }
        }

        Ok(())
    }

    fn set_color(&mut self, color: &str) -> Result<(), ApplyError> {
        let color = Rgba::parse_html(color).unwrap_or_default();

        match self.kind {
            GuiWidgetType::Progress => self.fill = Some(color),
            kind if kind.is_container() => self.background = Some(color),
            kind if kind.has_focus() => self.focus_color = Some(color),
            _ => return Err(self.fail("has no focus to colour")),
        }

        Ok(())
    }

    pub(crate) fn item_count(&self) -> i32 {
        i32::try_from(self.items.len()).unwrap_or(i32::MAX)
    }

    fn parse_index(&self, value: &str) -> Result<i32, ApplyError> {
        mono_number::parse_i32(value, NumberStyles::INTEGER)
            .ok_or_else(|| self.fail(&format!("can't parse {value}")))
    }

    fn fail(&self, reason: &str) -> ApplyError {
        ApplyError::Widget {
            id: self.id.clone(),
            reason: reason.to_owned(),
        }
    }
}

/// How far `ScriptWindow.SetColors` themed a widget: its base part themes every widget the window has, its own loop
/// stops at an exception.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WidgetTheme {
    pub(crate) is_base: bool,
    pub(crate) is_specific: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WidgetChange {
    /// `ReleaseFocus` ran: the widget was disabled or hidden.
    pub(crate) focus_release: bool,
}
