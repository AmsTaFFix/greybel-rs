use std::hash::{BuildHasher, BuildHasherDefault};

use rustc_hash::FxHasher;

use crate::error::ApplyError;
use crate::model::{
    CloseCause, GuiEvent, GuiEventType, GuiOp, GuiOpType, NodeId, ScriptWindow, Widget,
};

impl ScriptWindow {
    /// `ScriptWindow.Apply` for every op but `CreateWindow` and `CloseWindow`, which the host handles.
    pub(crate) fn apply(&mut self, op: &GuiOp, time: u64) -> Result<(), ApplyError> {
        self.time = time;
        self.invalidate_layout();

        match op.op {
            GuiOpType::AddWidget => self.add_widget(op),
            GuiOpType::SetWidget => {
                let node = self.require(op.id.as_deref())?;
                let change = self.nodes[node].apply(op, self.censor)?;

                if op.enabled.is_some() || op.visible.is_some() {
                    self.is_focus_update_due = true;
                }

                if change.focus_release {
                    self.release_focus(node);
                }

                Ok(())
            }
            GuiOpType::RemoveWidget => {
                let node = self.require(op.id.as_deref())?;

                self.remove_widget(node);

                Ok(())
            }
            GuiOpType::ShowWindow => {
                if !self.is_visible {
                    self.show_time = Some(time);
                }

                self.is_visible = true;
                self.set_focus(true);

                Ok(())
            }
            GuiOpType::CreateWindow | GuiOpType::CloseWindow => Ok(()),
        }
    }

    /// One frame of `ScriptWindow.Update`: theme colours after new widgets, `LinkFocus` after changes that move the
    /// focus, then at most one queued event once 200 ms passed since the previous.
    pub(crate) fn update(&mut self, time: u64) {
        self.time = time;

        if self.is_widget_update_due {
            self.is_widget_update_due = false;
            self.is_focus_update_due = true;

            if !self.set_colors() {
                return;
            }
        }

        if self.is_focus_update_due {
            self.is_focus_update_due = false;
            self.link_focus();
        }

        if let Some((id, kind)) = self.events.take_due(time) {
            self.send(Some(id), kind);
        }
    }

    /// `SendEvent`.
    pub(crate) fn raise(&mut self, node: NodeId, kind: GuiEventType) {
        let id = self.nodes[node].id.clone();

        self.events.push(&id, kind, self.time);
    }

    /// `SendToScript`.
    pub(crate) fn send(&mut self, id: Option<String>, kind: GuiEventType) {
        let values = self
            .widgets
            .iter()
            .filter_map(|(key, &node)| self.nodes[node].value().map(|value| (key.clone(), value)))
            .collect();

        self.outbox.push(GuiEvent {
            window: self.window,
            id,
            kind,
            values,
        });
    }

    /// `CloseTaskBar`: the queue is dropped and `close` sent at once.
    pub(crate) fn close_by_player(&mut self, time: u64) {
        self.time = time;
        self.events.close(time);
        self.send(None, GuiEventType::Close);
        self.closure = Some((time, CloseCause::Player));
        self.popup = None;
        self.edit = None;
        self.selection = None;
    }

    pub(crate) fn take_outbox(&mut self) -> Vec<GuiEvent> {
        std::mem::take(&mut self.outbox)
    }

    pub(crate) fn hash(id: &str) -> u64 {
        BuildHasherDefault::<FxHasher>::default().hash_one(id)
    }

    fn require(&self, id: Option<&str>) -> Result<NodeId, ApplyError> {
        let id = id.ok_or(ApplyError::MissingId)?;

        self.find(id)
            .ok_or_else(|| ApplyError::UnknownWidget(id.to_owned()))
    }

    /// `AddWidget`: the prefab is instantiated under its parent before the id is added, so a repeated id results in an
    /// unnamed widget in the window.
    fn add_widget(&mut self, op: &GuiOp) -> Result<(), ApplyError> {
        let parent = match op.parent.as_deref() {
            Some(parent) => Some(
                self.find(parent)
                    .ok_or_else(|| ApplyError::UnknownWidget(parent.to_owned()))?,
            ),
            None => None,
        };
        let id = op.id.as_deref().unwrap_or_default();
        let node = self.nodes.len();

        self.nodes.push(Widget::new(id, op.widget, parent));
        match parent {
            Some(parent) => self.nodes[parent].children.push(node),
            None => self.roots.push(node),
        }

        self.is_widget_update_due = true;

        if op.id.is_none() {
            return Err(ApplyError::MissingId);
        }

        if self.find(id).is_some() {
            return Err(ApplyError::DuplicateWidget(id.to_owned()));
        }

        self.widgets
            .insert_unique(Self::hash(id), id.to_owned(), node);
        self.nodes[node].apply(op, self.censor)?;

        Ok(())
    }

    /// `RemoveWidget`: every widget below it, inactive ones too, exits the dictionary in depth-first order.
    fn remove_widget(&mut self, node: NodeId) {
        let mut subtree = Vec::new();
        let mut stack = vec![node];

        while let Some(current) = stack.pop() {
            subtree.push(current);
            stack.extend(self.nodes[current].children.iter().rev());
        }

        for &current in &subtree {
            let id = self.nodes[current].id.clone();

            if let Some(index) = self.widgets.find(Self::hash(&id), |key| *key == id) {
                self.widgets.remove_at(index);
            }
        }

        self.release_focus(node);
        if self.popup.is_some_and(|popup| subtree.contains(&popup)) {
            self.popup = None;
        }

        for &current in &subtree {
            self.nodes[current].is_absent = true;
        }

        match self.nodes[node].parent {
            Some(parent) => self.nodes[parent].children.retain(|&child| child != node),
            None => self.roots.retain(|&root| root != node),
        }

        self.is_focus_update_due = true;
    }

    /// `ScriptWindow.SetColors`: the window's base theme reaches every widget; its own loop then gives the themed
    /// focuses their `selectedColor` in the dictionary's order, and an `IgnoreTheme` focus without a label (a coloured
    /// dropdown) throws there, which ends the frame's `Update`. False when it threw.
    fn set_colors(&mut self) -> bool {
        let nodes: Vec<NodeId> = self.widgets.values().copied().collect();

        for &node in &nodes {
            self.nodes[node].theme.is_base = true;
        }

        for node in nodes {
            let widget = &mut self.nodes[node];

            if !widget.kind.has_focus() || widget.kind.has_input() {
                continue;
            }

            if widget.focus_color.is_some() && !widget.kind.has_label() {
                self.invalidate_layout();

                return false;
            }

            widget.theme.is_specific = true;
        }

        self.invalidate_layout();

        true
    }
}
