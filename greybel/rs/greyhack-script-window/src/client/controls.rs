use crate::error::Refusal;
use crate::model::{GuiEventType, GuiWidgetType, NodeId, ScriptWindow, Selection};

impl ScriptWindow {
    pub(crate) fn click(&mut self, node: NodeId) {
        if !self.is_active_in_hierarchy(node) || !self.is_interactable(node) {
            return;
        }

        match self.nodes[node].kind {
            GuiWidgetType::Button => self.raise(node, GuiEventType::Click),
            GuiWidgetType::Checkbox => self.toggle(node),
            GuiWidgetType::Dropdown => self.open_popup(node),
            _ => {}
        }
    }

    /// `Toggle.InternalToggle`, whose `onValueChanged` calls `OnChange`.
    pub(crate) fn toggle(&mut self, node: NodeId) {
        let widget = &mut self.nodes[node];

        widget.is_on = !widget.is_on;
        self.invalidate_layout();
        self.raise(node, GuiEventType::Change);
    }

    /// A list item toggle's click. In the items' `ToggleGroup`, turning one on turns the others off, and each change
    /// calls `OnChange`, which the queue's de-duplication reduces to one event; the group lets an item switch off.
    pub(crate) fn toggle_item(&mut self, node: NodeId, index: usize) {
        let (has_group, can_switch_off) = self.read_list_group();
        let states = &mut self.nodes[node].item_states;
        let Some(&is_on) = states.get(index) else {
            return;
        };
        let mut change_count = 0;

        if is_on {
            if !has_group || can_switch_off {
                states[index] = false;
                change_count += 1;
            }
        } else {
            if has_group {
                for (other, state) in states.iter_mut().enumerate() {
                    if other != index && *state {
                        *state = false;
                        change_count += 1;
                    }
                }
            }

            states[index] = true;
            change_count += 1;
        }

        self.invalidate_layout();

        for _ in 0..change_count {
            self.raise(node, GuiEventType::Change);
        }
    }

    /// Whether the list prefab's items share a `ToggleGroup`, and whether it lets an item switch off.
    fn read_list_group(&self) -> (bool, bool) {
        let prefab = self.appearance.setup().widget(GuiWidgetType::List);
        let item = prefab
            .component("ScriptWidget")
            .and_then(|widget| widget.get("listItem"))
            .and_then(serde_json::Value::as_str)
            .and_then(|path| prefab.find(path.split('#').next().unwrap_or_default()));
        let group = item
            .and_then(|item| item.component("Toggle"))
            .and_then(|toggle| toggle.get("group"))
            .and_then(serde_json::Value::as_str)
            .and_then(|path| prefab.find(path.split('#').next().unwrap_or_default()))
            .and_then(|node| node.component("ToggleGroup"));

        (
            group.is_some(),
            group
                .and_then(|group| group.get("allowSwitchOff"))
                .and_then(serde_json::Value::as_bool)
                .unwrap_or_default(),
        )
    }

    /// `TMP_Dropdown.Show`: the item of the value is selected.
    pub(crate) fn open_popup(&mut self, node: NodeId) {
        if self.nodes[node].items.is_empty() {
            return;
        }

        let index = usize::try_from(self.nodes[node].option).unwrap_or(0);

        self.edit = None;
        self.popup = Some(node);
        self.selection = Some(Selection::PopupItem(node, index));
        self.invalidate_layout();
    }

    /// `TMP_Dropdown.OnSelectItem`: the value changes, with `OnChange` if it differs, and the list hides.
    pub(crate) fn choose(&mut self, node: NodeId, index: usize) {
        let option = i32::try_from(index).unwrap_or(i32::MAX);

        if option != self.nodes[node].option {
            self.nodes[node].option = option;
            self.raise(node, GuiEventType::Change);
        }

        self.close_popup(node);
    }

    /// `TMP_Dropdown.Hide`, which selects the dropdown.
    pub(crate) fn close_popup(&mut self, node: NodeId) {
        self.popup = None;
        self.selection = Some(Selection::Widget(node));
        self.invalidate_layout();
    }

    /// The scripted `change`: a value the widget can't take, or the value it has, is refused.
    pub(crate) fn change(&mut self, node: NodeId, value: Option<&str>) -> Result<(), Refusal> {
        let widget = &self.nodes[node];
        let (id, kind, is_on, option, count, current_item) = (
            widget.id.clone(),
            widget.kind,
            widget.is_on,
            widget.option,
            widget.item_count(),
            widget.selection_index(),
        );
        let invalid = || Refusal::InvalidValue {
            id: id.clone(),
            value: value.unwrap_or_default().to_owned(),
        };
        let index = value.map(|value| value.trim().parse::<i32>().map_err(|_| invalid()));

        match kind {
            GuiWidgetType::Checkbox => {
                let target = match value {
                    None => !is_on,
                    Some("1" | "true") => true,
                    Some("0" | "false") => false,
                    Some(_) => return Err(invalid()),
                };

                if target == is_on {
                    return Err(Refusal::SameValue(id));
                }

                self.toggle(node);
            }
            GuiWidgetType::Dropdown => {
                let index = index.ok_or_else(invalid)??;

                if !(0..count).contains(&index) {
                    return Err(invalid());
                }

                if index == option {
                    return Err(Refusal::SameValue(id));
                }

                self.choose(node, usize::try_from(index).unwrap_or_default());
            }
            GuiWidgetType::List => {
                let index = index.ok_or_else(invalid)??;

                if !(-1..count).contains(&index) {
                    return Err(invalid());
                }

                if index == current_item {
                    return Err(Refusal::SameValue(id));
                }

                let item = usize::try_from(index)
                    .or_else(|_| usize::try_from(current_item))
                    .unwrap_or_default();

                self.toggle_item(node, item);

                if self.nodes[node].selection_index() != index {
                    return Err(invalid());
                }
            }
            _ => return Err(self.wrong_kind(node, "change")),
        }

        Ok(())
    }

    pub(crate) fn require_usable(&self, id: &str) -> Result<NodeId, Refusal> {
        let node = self
            .find(id)
            .ok_or_else(|| Refusal::UnknownWidget(id.to_owned()))?;

        if !self.is_active_in_hierarchy(node) {
            return Err(Refusal::Invisible(id.to_owned()));
        }

        if !self
            .ancestry(node)
            .all(|current| self.nodes[current].is_interactable)
        {
            return Err(Refusal::Inactive(id.to_owned()));
        }

        Ok(node)
    }

    pub(crate) fn wrong_kind(&self, node: NodeId, action: &'static str) -> Refusal {
        Refusal::WrongKind {
            id: self.nodes[node].id.clone(),
            kind: self.nodes[node].kind.name(),
            action,
        }
    }
}
