use crate::model::{GuiWidgetType, HitTarget, ScriptWindow, Selection};

impl ScriptWindow {
    pub(crate) fn pointer_down(&mut self, point: [f32; 2]) {
        if !self.is_visible {
            return;
        }

        if !self.has_focus {
            self.set_focus(true);
        }

        let target = self.hit_test(point);

        self.press = Some(target);

        if self.popup.is_some() {
            return;
        }

        let selection = match target {
            HitTarget::Widget(node) if self.nodes[node].kind.has_focus() => {
                Some(Selection::Widget(node))
            }
            HitTarget::ListItem(node, index) => Some(Selection::ListItem(node, index)),
            _ => None,
        };

        match selection {
            Some(selection) if self.is_interactable(Self::owner(selection)) => {
                self.select(Some(selection));
            }
            Some(_) => {}
            None => self.select(None),
        }
    }

    /// The click, if the pointer comes up where it went down, then `LateUpdate`'s release of a selected widget that
    /// isn't an input field. True when the click was on the close button.
    pub(crate) fn pointer_up(&mut self, point: [f32; 2]) -> bool {
        let target = self.hit_test(point);
        let press = self.press.take();

        if press == Some(target) {
            match target {
                HitTarget::Close => return true,
                HitTarget::Widget(node) => self.click(node),
                HitTarget::ListItem(node, index) if self.is_interactable(node) => {
                    self.toggle_item(node, index);
                }
                HitTarget::PopupItem(node, index) => self.choose(node, index),
                HitTarget::Blocker => {
                    if let Some(dropdown) = self.popup {
                        self.close_popup(dropdown);
                    }
                }
                _ => {}
            }
        }

        if let Some(Selection::Widget(node)) = self.selection
            && !self.nodes[node].kind.has_input()
        {
            self.select(None);
        }

        false
    }

    /// `ScrollRect.OnScroll` of the list or window under the point (`scrollSensitivity` units a notch), or a text
    /// field's line scroll.
    pub(crate) fn wheel(&mut self, point: [f32; 2], notches: f32) {
        let target = self.hit_test(point);
        let scene = self.scene();
        let node = match target {
            HitTarget::ListItem(node, _) | HitTarget::Widget(node) => Some(node),
            _ => None,
        };

        if let Some(node) = node
            && let Some(root) = scene.widgets[node]
        {
            let tree = &scene.tree;

            if let Some(scroll) = tree.nodes[root].scroll_rect {
                let range = Self::find_scroll_range(&scene, root);

                if range > 0.0 {
                    let widget = &mut self.nodes[node];

                    widget.scroll =
                        (widget.scroll + notches * scroll.sensitivity / range).clamp(0.0, 1.0);
                    self.invalidate_layout();
                }

                return;
            }

            if self.nodes[node].kind == GuiWidgetType::TextArea
                && let Some(text) = scene.parts[node]
                    .and_then(|parts| parts.input)
                    .and_then(|field| tree.nodes[field].input_field)
                    .and_then(|field| field.text)
                && let Some(content) = &tree.nodes[text].text
            {
                let line = self
                    .appearance
                    .text()
                    .line_height(&content.style.font, content.style.size);
                let widget = &mut self.nodes[node];

                widget.scroll = (widget.scroll + notches * line).max(0.0);
                self.invalidate_layout();

                return;
            }
        }

        if let Some(scroll_view) = scene.scroll_view
            && let Some(scroll) = scene.tree.nodes[scroll_view].scroll_rect
        {
            let range = Self::find_scroll_range(&scene, scroll_view);

            if range > 0.0 {
                self.scroll = (self.scroll + notches * scroll.sensitivity / range).clamp(0.0, 1.0);
                self.invalidate_layout();
            }
        }
    }

    /// How far a `ScrollRect`'s content scrolls, in window units.
    fn find_scroll_range(scene: &crate::scene::WindowScene, node: crate::ui::UiId) -> f32 {
        let tree = &scene.tree;
        let Some(scroll) = tree.nodes[node].scroll_rect else {
            return 0.0;
        };
        let viewport = scroll
            .viewport
            .map_or(0.0, |viewport| tree.nodes[viewport].rect.height);
        let content = scroll
            .content
            .map_or(0.0, |content| tree.nodes[content].rect.height);

        (content - viewport).max(0.0)
    }
}
