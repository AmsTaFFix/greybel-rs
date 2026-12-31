use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use mono_dictionary::Dictionary;

use crate::censor::Censor;
use crate::client::EventQueue;
use crate::model::{GuiEvent, GuiOp, HitTarget, NodeId, Selection, TextEdit, Widget};
use crate::scene::WindowScene;
use crate::style::Appearance;

#[derive(Debug, Clone)]
pub struct ScriptWindow {
    pub(crate) appearance: Arc<Appearance>,
    pub(crate) censor: Censor,
    pub(crate) window: i32,
    pub(crate) title: String,
    pub(crate) program: String,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) is_visible: bool,
    /// The uDialog has focus (`Ventana.IsFocused`).
    pub(crate) has_focus: bool,
    pub(crate) nodes: Vec<Widget>,
    /// `content`'s children.
    pub(crate) roots: Vec<NodeId>,
    /// `ScriptWindow.widgets`, in the Mono dictionary's order.
    pub(crate) widgets: Dictionary<String, NodeId>,
    pub(crate) events: EventQueue,
    /// The `Selectable`s `LinkFocus` link, in order.
    pub(crate) focus_chain: Vec<NodeId>,
    /// The links' navigation mode is `Explicit`, not `None` (`UnFocus`).
    pub(crate) is_navigation_enabled: bool,
    /// `EventSystem.currentSelectedGameObject`.
    pub(crate) selection: Option<Selection>,
    pub(crate) edit: Option<TextEdit>,
    pub(crate) popup: Option<NodeId>,
    pub(crate) hover: Option<HitTarget>,
    pub(crate) press: Option<HitTarget>,
    /// How far the content is scrolled, as a share of its range, 0 at the top.
    pub(crate) scroll: f32,
    pub(crate) is_widget_update_due: bool,
    pub(crate) is_focus_update_due: bool,
    pub(crate) creation_time: u64,
    pub(crate) show_time: Option<u64>,
    pub(crate) closure: Option<(u64, CloseCause)>,
    pub(crate) time: u64,
    pub(crate) outbox: Vec<GuiEvent>,
    /// The page draws the edited field's text, caret and selection in a native field.
    pub(crate) is_editor_native: bool,
    scene_cache: RefCell<Option<Rc<WindowScene>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseCause {
    /// A `CloseWindow` op: `close`, or the program's end.
    Program,
    /// The player's close button (`CloseTaskBar`).
    Player,
    /// A `CreateWindow` op replaced the window.
    #[serde(rename = "replaced")]
    Replacement,
    /// The page closed it (`Terminal.CloseWindow`).
    Page,
}

impl ScriptWindow {
    /// How far the blocker behind an open dropdown list reaches around it: over the entire canvas.
    pub(crate) const BLOCKER_REACH: f32 = 100_000.0;

    /// `ScriptWindow.Create`: the dialog starts hidden.
    pub(crate) fn create(
        appearance: Arc<Appearance>,
        censor: Censor,
        op: &GuiOp,
        time: u64,
    ) -> Self {
        Self {
            appearance,
            censor,
            window: op.window,
            title: op.text.clone().unwrap_or_default(),
            program: op.program.clone().unwrap_or_default(),
            width: op.width,
            height: op.height,
            is_visible: false,
            has_focus: false,
            nodes: Vec::new(),
            roots: Vec::new(),
            widgets: Dictionary::new(),
            events: EventQueue::default(),
            focus_chain: Vec::new(),
            is_navigation_enabled: false,
            selection: None,
            edit: None,
            popup: None,
            hover: None,
            press: None,
            scroll: 0.0,
            is_widget_update_due: false,
            is_focus_update_due: false,
            creation_time: time,
            show_time: None,
            closure: None,
            time,
            outbox: Vec::new(),
            is_editor_native: false,
            scene_cache: RefCell::new(None),
        }
    }

    #[must_use]
    pub const fn id(&self) -> i32 {
        self.window
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    #[must_use]
    pub const fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.is_visible
    }

    #[must_use]
    pub const fn has_focus(&self) -> bool {
        self.has_focus
    }

    #[must_use]
    pub const fn closure(&self) -> Option<(u64, CloseCause)> {
        self.closure
    }

    #[must_use]
    pub const fn show_time(&self) -> Option<u64> {
        self.show_time
    }

    #[must_use]
    pub const fn creation_time(&self) -> u64 {
        self.creation_time
    }

    #[must_use]
    pub const fn events(&self) -> &EventQueue {
        &self.events
    }

    #[must_use]
    pub fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    #[must_use]
    pub fn widget(&self, id: &str) -> Option<&Widget> {
        self.find(id).map(|node| &self.nodes[node])
    }

    /// The widgets in the order of the window's dictionary, which `values` follows.
    pub fn widgets(&self) -> impl Iterator<Item = &Widget> {
        self.widgets.values().map(|&node| &self.nodes[node])
    }

    /// The ids of the focus chain, in Tab order.
    #[must_use]
    pub fn focus_order(&self) -> Vec<&str> {
        self.focus_chain
            .iter()
            .map(|&node| self.nodes[node].id.as_str())
            .collect()
    }

    #[must_use]
    pub const fn selection(&self) -> Option<Selection> {
        self.selection
    }

    /// The id of the selected widget, with the index of a list or dropdown item.
    #[must_use]
    pub fn selection_id(&self) -> Option<(&str, Option<usize>)> {
        self.selection.map(|selection| match selection {
            Selection::Widget(node) => (self.nodes[node].id.as_str(), None),
            Selection::ListItem(node, index) | Selection::PopupItem(node, index) => {
                (self.nodes[node].id.as_str(), Some(index))
            }
        })
    }

    #[must_use]
    pub fn edit_target(&self) -> Option<&str> {
        self.edit
            .as_ref()
            .map(|edit| self.nodes[edit.node].id.as_str())
    }

    #[must_use]
    pub fn open_dropdown(&self) -> Option<&str> {
        self.popup.map(|node| self.nodes[node].id.as_str())
    }

    pub(crate) fn find(&self, id: &str) -> Option<NodeId> {
        self.widgets
            .get(Self::hash(id), |key| key == id)
            .map(|(_, &node)| node)
    }

    /// The node is in the hierarchy and every node up to the content is active (`activeInHierarchy`).
    pub(crate) fn is_active_in_hierarchy(&self, node: NodeId) -> bool {
        self.ancestry(node)
            .all(|node| self.nodes[node].is_active && !self.nodes[node].is_absent)
    }

    /// `Selectable.IsInteractable` of a part of the widget: every `CanvasGroup` up to the content allows it.
    pub(crate) fn is_interactable(&self, node: NodeId) -> bool {
        self.ancestry(node)
            .all(|node| self.nodes[node].is_interactable)
    }

    pub(crate) fn scene(&self) -> Rc<WindowScene> {
        if let Some(scene) = self.scene_cache.borrow().as_ref() {
            return Rc::clone(scene);
        }

        let scene = Rc::new(WindowScene::build(self));

        *self.scene_cache.borrow_mut() = Some(Rc::clone(&scene));

        scene
    }

    pub(crate) fn invalidate_layout(&self) {
        self.scene_cache.borrow_mut().take();
    }

    /// The active nodes below the content, depth first, as `GetComponentsInChildren` without inactive ones.
    pub(crate) fn active_nodes(&self) -> Vec<NodeId> {
        let mut order = Vec::new();
        let mut stack: Vec<NodeId> = self.roots.iter().rev().copied().collect();

        while let Some(node) = stack.pop() {
            if !self.nodes[node].is_active || self.nodes[node].is_absent {
                continue;
            }

            order.push(node);
            stack.extend(self.nodes[node].children.iter().rev());
        }

        order
    }

    pub(crate) fn is_within(&self, node: NodeId, ancestor: NodeId) -> bool {
        self.ancestry(node).any(|current| current == ancestor)
    }

    /// The node and its ancestors up to the content.
    pub(crate) fn ancestry(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(Some(node), |&current| self.nodes[current].parent)
    }
}
