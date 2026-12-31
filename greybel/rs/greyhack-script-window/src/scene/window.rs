use crate::layout::{Padding, Rect, UiLayout};
use crate::model::{NodeId, ScriptWindow};
use crate::scene::SceneBuilder;
use crate::ui::{UiId, UiTree};

#[derive(Debug)]
pub(crate) struct WindowScene {
    pub(crate) tree: UiTree,
    pub(crate) root: UiId,
    /// The roots drawn after the window, in order: the blocker and the dropdown list.
    pub(crate) overlays: Vec<UiId>,
    /// The root of each model widget that is in the hierarchy.
    pub(crate) widgets: Vec<Option<UiId>>,
    /// Each model widget's `ScriptWidget` references.
    pub(crate) parts: Vec<Option<WidgetComponentTable>>,
    /// The window's area with its glow, in window units.
    pub(crate) bounds: Rect,
    pub(crate) scroll_view: Option<UiId>,
}

/// A `ScriptWidget`'s references into its instance.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct WidgetComponentTable {
    pub(crate) label: Option<UiId>,
    pub(crate) input: Option<UiId>,
    pub(crate) toggle: Option<UiId>,
    pub(crate) dropdown: Option<UiId>,
    pub(crate) progress: Option<UiId>,
    pub(crate) list_item: Option<UiId>,
    pub(crate) focus: Option<UiId>,
    pub(crate) group: Option<UiId>,
    pub(crate) background: Option<UiId>,
}

impl WindowScene {
    /// `ScriptWidget.BackgroundPaddingX` and `BackgroundPaddingY`: a coloured row or column's group padding.
    pub(crate) const BACKGROUND_PADDING: Padding = Padding::new(8.0, 8.0, 6.0, 6.0);

    #[expect(
        clippy::cast_precision_loss,
        reason = "Window sizes are at most 1600 by 1000"
    )]
    pub(crate) fn build(window: &ScriptWindow) -> Self {
        let setup = window.appearance.setup();
        let mut builder = SceneBuilder {
            window,
            setup,
            tree: UiTree::default(),
            widgets: vec![None; window.nodes.len()],
            parts: vec![None; window.nodes.len()],
        };
        let root = builder.build_window();
        let size = Rect::new(0.0, 0.0, window.width as f32, window.height as f32);
        let scroll_view = Self::find_component_path(&setup.window, "ScriptWindow", "content")
            .and_then(|path| builder.tree.find(root, &path))
            .and_then(|content| builder.tree.nodes[content].parent)
            .and_then(|viewport| builder.tree.nodes[viewport].parent);

        if let Some(scroll_view) = scroll_view {
            builder.tree.nodes[scroll_view].scroll = window.scroll;
        }

        UiLayout::new(&mut builder.tree, setup, window.appearance.text()).arrange(root, size);

        let mut overlays = Vec::new();

        if let Some(node) = window.popup
            && let Some(dropdown) = builder.widgets[node]
        {
            overlays.extend(builder.build_popup(node, dropdown));
        }

        let bounds = Self::find_bounds(&builder.tree, root);

        Self {
            tree: builder.tree,
            root,
            overlays,
            widgets: builder.widgets,
            parts: builder.parts,
            bounds,
            scroll_view,
        }
    }

    pub(crate) fn widget_rect(&self, node: NodeId) -> Option<Rect> {
        self.widgets
            .get(node)
            .copied()
            .flatten()
            .filter(|&root| self.tree.is_active_in_hierarchy(root))
            .map(|root| self.tree.nodes[root].rect)
    }

    /// The node of a reference path such as `Text Area/Text#TextMeshProUGUI` of a component of a prefab node.
    pub(crate) fn find_component_path(
        prefab: &crate::style::PrefabNode,
        component: &str,
        field: &str,
    ) -> Option<String> {
        prefab
            .component(component)?
            .get(field)?
            .as_str()
            .map(|path| path.split('#').next().unwrap_or_default().to_owned())
    }

    /// The window's rectangle with every image of its frame, such as the glow around it.
    fn find_bounds(tree: &UiTree, root: UiId) -> Rect {
        let mut bounds = tree.nodes[root].rect;
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            let ui = &tree.nodes[node];

            if !ui.is_active || ui.scroll_rect.is_some() {
                continue;
            }

            if ui.image.as_ref().is_some_and(|image| image.is_enabled) {
                let rect = ui.rect;
                let left = bounds.x.min(rect.x);
                let top = bounds.y.min(rect.y);

                bounds = Rect::new(
                    left,
                    top,
                    bounds.right().max(rect.right()) - left,
                    bounds.bottom().max(rect.bottom()) - top,
                );
            }

            stack.extend(ui.children.iter().copied());
        }

        bounds
    }
}
