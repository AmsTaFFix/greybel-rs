use crate::model::{GuiWidgetType, HitTarget, NodeId, ScriptWindow};
use crate::scene::{WidgetComponentTable, WindowScene};
use crate::style::{Rgba, ThemeCondition, WindowSetup};
use crate::ui::{UiId, UiTree};

pub(crate) struct SceneBuilder<'a> {
    pub(crate) window: &'a ScriptWindow,
    pub(crate) setup: &'a WindowSetup,
    pub(crate) tree: UiTree,
    pub(crate) widgets: Vec<Option<UiId>>,
    pub(crate) parts: Vec<Option<WidgetComponentTable>>,
}

impl SceneBuilder<'_> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "Window sizes are at most 1600 by 1000"
    )]
    pub(crate) fn build_window(&mut self) -> UiId {
        let setup = self.setup;
        let window = self.window;
        let root = self.tree.instantiate(&setup.window, None);

        self.tree.nodes[root].transform.size_delta = [window.width as f32, window.height as f32];
        self.tree.nodes[root].target = Some(HitTarget::Body);
        self.apply_theme(root, "window", |condition| {
            matches!(
                condition,
                ThemeCondition::Always | ThemeCondition::Local | ThemeCondition::User
            )
        });

        let dialog = WindowSetup::read_dialog_paths(&setup.window);

        if let Some(title) = dialog
            .title_text
            .and_then(|path| self.tree.find(root, &path))
            && let Some(text) = &mut self.tree.nodes[title].text
        {
            window.title.clone_into(&mut text.content);
        }

        for (path, target) in [
            (dialog.title, HitTarget::Title),
            (dialog.close, HitTarget::Close),
            (dialog.minimize, HitTarget::Minimize),
            (dialog.maximize, HitTarget::Maximize),
        ] {
            if let Some(node) = path.and_then(|path| self.tree.find(root, &path)) {
                self.tree.nodes[node].target = Some(target);
            }
        }

        let content = WindowScene::find_component_path(&setup.window, "ScriptWindow", "content")
            .and_then(|path| self.tree.find(root, &path))
            .unwrap_or(root);

        for &node in &window.roots {
            self.add_widget(node, content);
        }

        root
    }

    /// `Object.Instantiate(widgetPrefabs[type], parent)` with the widget's state as its `ScriptWidget` set it.
    #[expect(clippy::too_many_lines, reason = "One branch per widget prefab")]
    fn add_widget(&mut self, node: NodeId, parent: UiId) {
        let window = self.window;
        let widget = &window.nodes[node];

        if widget.is_absent {
            return;
        }

        let prefab = self.setup.widget(widget.kind);
        let root = self.tree.instantiate(prefab, Some(parent));
        let parts = self.read_parts(prefab, root);

        self.widgets[node] = Some(root);
        self.parts[node] = Some(parts);
        self.tree.nodes[root].is_active = widget.is_active;
        self.tree.nodes[root].target = Some(HitTarget::Widget(node));

        // `ScriptWidget.SetColor` when the op applied, then the theme of the frame after it, which overrides it where
        // its targets apply to coloured widgets too (a dropdown's colours).
        if let (Some(focus), Some(color)) = (parts.focus, widget.focus_color)
            && let Some(selectable) = &mut self.tree.nodes[focus].selectable
        {
            let highlight = color.lerp(Rgba::WHITE, 0.3);

            selectable.colors.normal = color;
            selectable.colors.highlight = highlight;
            selectable.colors.press = color;
            selectable.colors.selection = highlight;
            selectable.colors.inactive = color;
        }

        if widget.theme.is_base {
            let is_custom = widget.focus_color.is_some();
            let is_specific = widget.theme.is_specific;

            self.apply_theme(
                root,
                widget.kind.prefab_name(),
                |condition| match condition {
                    ThemeCondition::Always => true,
                    ThemeCondition::Standard => !is_custom,
                    ThemeCondition::Custom => is_custom && is_specific,
                    _ => false,
                },
            );

            if !is_specific {
                self.reset_own_theme(prefab, root, widget.kind);
            }
        }

        if let Some(group) = parts.group
            && let Some(canvas_group) = &mut self.tree.nodes[group].canvas_group
        {
            canvas_group.is_interactable = widget.is_interactable;
            canvas_group.alpha = widget.alpha;
        }

        if let Some(label) = parts.label
            && let Some(text) = &mut self.tree.nodes[label].text
        {
            widget.text.clone_into(&mut text.content);
        }

        match widget.kind {
            GuiWidgetType::Input | GuiWidgetType::Password | GuiWidgetType::TextArea => {
                self.set_input(node, root, parts);
            }
            GuiWidgetType::Checkbox => {
                if let Some(toggle) = parts
                    .toggle
                    .and_then(|toggle| self.tree.nodes[toggle].toggle.as_mut())
                {
                    toggle.is_on = widget.is_on;
                }
            }
            GuiWidgetType::Dropdown => {
                let caption = usize::try_from(widget.option)
                    .ok()
                    .and_then(|option| widget.items.get(option))
                    .cloned()
                    .unwrap_or_default();

                if let Some(text) = parts
                    .dropdown
                    .and_then(|dropdown| self.tree.nodes[dropdown].dropdown)
                    .and_then(|dropdown| dropdown.caption)
                    .and_then(|caption| self.tree.nodes[caption].text.as_mut())
                {
                    text.content = caption;
                }
            }
            GuiWidgetType::List => self.set_list(node, root, parts),
            GuiWidgetType::Progress => {
                if let Some(slider_node) = parts.progress
                    && let Some(slider) = &mut self.tree.nodes[slider_node].slider
                {
                    slider.value = widget.progress;

                    let range = slider.max - slider.min;
                    let share = if range > 0.0 {
                        ((widget.progress - slider.min) / range).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };

                    if let Some(fill) = slider.fill {
                        let transform = &mut self.tree.nodes[fill].transform;

                        // `Slider.UpdateVisuals` starts the fill's anchors from the entire area.
                        transform.anchor_min = [0.0, 0.0];
                        transform.anchor_max = [share, 1.0];

                        if let (Some(color), Some(image)) =
                            (widget.fill, self.tree.nodes[fill].image.as_mut())
                        {
                            image.color = color;
                        }
                    }
                }
            }
            GuiWidgetType::Row | GuiWidgetType::Column => {
                if let Some(color) = widget.background {
                    if let Some(image) = parts
                        .background
                        .and_then(|background| self.tree.nodes[background].image.as_mut())
                    {
                        image.color = color;
                        image.is_enabled = true;
                    }

                    if let Some(group) = &mut self.tree.nodes[root].group {
                        group.padding = WindowScene::BACKGROUND_PADDING;
                    }
                }
            }
            GuiWidgetType::Label | GuiWidgetType::Button => {}
        }

        for &child in &widget.children {
            self.add_widget(child, root);
        }
    }

    /// `ActivarVentanaInputs` makes input fields interactable only while the window has focus.
    fn set_input(&mut self, node: NodeId, root: UiId, parts: WidgetComponentTable) {
        let window = self.window;
        let widget = &window.nodes[node];
        let field_setup = self.setup.input_field(widget.kind);
        let Some(field_node) = parts.input else {
            return;
        };
        let Some(field) = self.tree.nodes[field_node].input_field else {
            return;
        };
        let display_text = match field_setup.mask {
            Some(mask) => mask.to_string().repeat(widget.input.encode_utf16().count()),
            None => widget.input.clone(),
        };
        let font = field.text.and_then(|text| {
            self.tree.nodes[text]
                .text
                .as_ref()
                .map(|text| (text.style.font.clone(), text.style.size))
        });

        if let Some(text) = field.text {
            if let Some(content) = &mut self.tree.nodes[text].text {
                content.content = display_text;
            }

            self.tree.nodes[text].scroll = widget.scroll;
        }

        if let Some(placeholder) = field
            .placeholder
            .and_then(|placeholder| self.tree.nodes[placeholder].text.as_mut())
        {
            placeholder.is_enabled = widget.input.is_empty();
        }

        if let Some(selectable) = &mut self.tree.nodes[field_node].selectable {
            selectable.is_interactable &= window.has_focus;
        }

        if widget.extra_lines != 0
            && let Some((font, size)) = font
            && let Some(element) = &mut self.tree.nodes[root].element
        {
            #[expect(clippy::cast_precision_loss, reason = "Rows are at most 20")]
            let lines = widget.extra_lines as f32;

            element.ideal[1] += lines * window.appearance.text().line_height(&font, size);
        }
    }

    /// `ScriptWidget.SetItems` and `SetVisibleRows` of a list: a copy of the item template per item, after it.
    fn set_list(&mut self, node: NodeId, root: UiId, parts: WidgetComponentTable) {
        let widget = &self.window.nodes[node];
        let Some(template) = parts.list_item else {
            return;
        };
        let Some(content) = self.tree.nodes[template].parent else {
            return;
        };
        let item_height = self.tree.nodes[template]
            .element
            .map_or(0.0, |element| element.ideal[1]);

        for (index, item) in widget.items.iter().enumerate() {
            let copy = self.tree.clone_subtree(template, content);

            self.tree.nodes[copy].is_active = true;
            self.tree.nodes[copy].target = Some(HitTarget::ListItem(node, index));

            if let Some(toggle) = &mut self.tree.nodes[copy].toggle {
                toggle.is_on = widget.item_states.get(index).copied().unwrap_or_default();
            }

            if let Some(text) = self.find_text(copy) {
                item.clone_into(&mut self.tree.nodes[text].text.as_mut().expect("a text").content);
            }
        }

        self.tree.nodes[root].scroll = widget.scroll;

        if let Some(rows) = widget.list_rows
            && let Some(element) = &mut self.tree.nodes[root].element
        {
            #[expect(clippy::cast_precision_loss, reason = "Rows are at most 20")]
            let height = rows as f32 * item_height;

            element.ideal[1] = height;
        }
    }

    /// The first text below a node, as `GetComponentInChildren<TMP_Text>` finds it.
    pub(crate) fn find_text(&self, node: UiId) -> Option<UiId> {
        let mut stack = vec![node];

        while let Some(current) = stack.pop() {
            if self.tree.nodes[current].text.is_some() {
                return Some(current);
            }

            stack.extend(self.tree.nodes[current].children.iter().rev().copied());
        }

        None
    }

    fn read_parts(&self, prefab: &crate::style::PrefabNode, root: UiId) -> WidgetComponentTable {
        let find = |field: &str| {
            WindowScene::find_component_path(prefab, "ScriptWidget", field)
                .and_then(|path| self.tree.find(root, &path))
        };

        WidgetComponentTable {
            label: find("label"),
            input: find("input"),
            toggle: find("toggle"),
            dropdown: find("dropdown"),
            progress: find("progress"),
            list_item: find("listItem"),
            focus: find("focus"),
            group: find("group"),
            background: find("background"),
        }
    }
}
