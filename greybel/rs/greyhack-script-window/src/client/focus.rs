use crate::model::{NodeId, ScriptWindow, Selection, TextEdit};

impl ScriptWindow {
    /// The uDialog gains focus (`OnEnableSelectables` restores the links' navigation) or loses it to a click
    /// elsewhere, which deselects (`UnFocus` clears the links' navigation).
    pub fn set_focus(&mut self, has_focus: bool) {
        self.has_focus = has_focus;
        self.is_navigation_enabled = has_focus;

        if !has_focus {
            self.select(None);
        }
    }

    /// `EventSystem.SetSelectedGameObject`: the old selection's input field ends its edit, a newly selected input field
    /// starts.
    pub(crate) fn select(&mut self, selection: Option<Selection>) {
        if self.selection == selection {
            return;
        }

        self.edit = None;
        self.selection = selection;
        self.invalidate_layout();

        if let Some(Selection::Widget(node)) = selection
            && self.nodes[node].kind.has_input()
        {
            self.begin_edit(node);
        }
    }

    /// `TMP_InputField.ActivateInputField`: with `onFocusSelectAll`, the text is selected.
    pub(crate) fn begin_edit(&mut self, node: NodeId) {
        let input = &self.nodes[node].input;
        let length = input.chars().count();
        let selects_all = self
            .appearance
            .setup()
            .input_field(self.nodes[node].kind)
            .selects_all_on_focus;

        self.edit = Some(TextEdit {
            node,
            caret: length,
            anchor: if selects_all { 0 } else { length },
            original: input.clone(),
        });
        self.invalidate_layout();
    }

    pub(crate) const fn owner(selection: Selection) -> NodeId {
        match selection {
            Selection::Widget(node)
            | Selection::ListItem(node, _)
            | Selection::PopupItem(node, _) => node,
        }
    }

    /// `ScriptWidget.ReleaseFocus`: a selection in the widget's subtree is cleared; an open dropdown list in it closes
    /// with its dropdown.
    pub(crate) fn release_focus(&mut self, node: NodeId) {
        if self
            .selection
            .is_some_and(|selection| self.is_within(Self::owner(selection), node))
        {
            self.select(None);
        }

        if self.popup.is_some_and(|popup| self.is_within(popup, node))
            && !self.is_active_in_hierarchy(node)
        {
            self.popup = None;
        }
    }

    /// `LinkFocus`: the interactable focusables of the active widgets, depth first, each link left and right to its
    /// neighbours with wrap; unless the window has focus, `UnFocus` sets the links' navigation to none.
    pub(crate) fn link_focus(&mut self) {
        self.focus_chain = self
            .active_nodes()
            .into_iter()
            .filter(|&node| self.nodes[node].kind.has_focus() && self.nodes[node].is_interactable)
            .collect();
        self.is_navigation_enabled = self.has_focus;
    }

    /// The focus chain's neighbour of `node`, which the explicit `selectOnRight` (or `selectOnLeft`) names.
    pub(crate) fn neighbour(&self, node: NodeId, is_reverse: bool) -> Option<NodeId> {
        let count = self.focus_chain.len();
        let position = self.focus_chain.iter().position(|&link| link == node)?;
        let next = if is_reverse {
            (position + count - 1) % count
        } else {
            (position + 1) % count
        };

        Some(self.focus_chain[next])
    }
}
