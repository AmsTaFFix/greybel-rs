use crate::layout::{Rect, UiLayout};
use crate::model::{HitTarget, NodeId, ScriptWindow};
use crate::scene::SceneBuilder;
use crate::style::Rgba;
use crate::ui::{ImageKind, UiId, UiImage};

impl SceneBuilder<'_> {
    /// `TMP_Dropdown.Show` places the blocker below the list on the Unity canvas.
    pub(crate) fn build_popup(&mut self, node: NodeId, dropdown: UiId) -> Vec<UiId> {
        let widget = &self.window.nodes[node];
        let Some(parts) = self.tree.nodes[dropdown].dropdown else {
            return Vec::new();
        };
        let (Some(template), Some(item_text)) = (parts.template, parts.item_text) else {
            return Vec::new();
        };
        let Some(item_template) = self
            .tree
            .ancestry(item_text)
            .find(|&ancestor| self.tree.nodes[ancestor].toggle.is_some())
        else {
            return Vec::new();
        };
        let Some(content) = self.tree.nodes[item_template].parent else {
            return Vec::new();
        };
        let dropdown_rect = self.tree.nodes[dropdown].rect;
        let blocker = self.tree.nodes.len();

        self.tree.nodes.push(crate::ui::UiNode {
            image: Some(UiImage {
                is_enabled: true,
                color: Rgba::TRANSPARENT,
                sprite: None,
                kind: ImageKind::Simple,
                has_fill_center: true,
                pixels_per_unit_multiplier: 1.0,
                is_raycast_target: true,
            }),
            target: Some(HitTarget::Blocker),
            ..Self::create_empty("Blocker")
        });

        let canvas = self.tree.nodes.len();

        self.tree.nodes.push(Self::create_empty("Canvas"));

        let list = self.tree.clone_subtree(template, canvas);
        let mapping = |id: UiId| list + (id - template);
        let content = mapping(content);
        let item_template = mapping(item_template);
        let item = self.tree.nodes[item_template].transform;
        let content_height = self.tree.nodes[content].transform.size_delta[1];
        let item_height = item.size_delta[1];
        let offset_min = item.anchor_min[1] * content_height + item.anchored_position[1]
            - item_height * item.pivot[1];
        let offset_max = offset_min + item_height - content_height;
        #[expect(
            clippy::cast_precision_loss,
            reason = "A dropdown has at most 100 items"
        )]
        let count = widget.items.len() as f32;
        let items_height = item_height * count + offset_min - offset_max;

        self.tree.nodes[list].is_active = true;
        self.tree.nodes[list].target = Some(HitTarget::Body);
        self.tree.nodes[content].transform.size_delta[1] = items_height;

        for (index, option) in widget.items.iter().enumerate() {
            let copy = self.tree.clone_subtree(item_template, content);
            #[expect(
                clippy::cast_precision_loss,
                reason = "A dropdown has at most 100 items"
            )]
            let row = (widget.items.len() - 1 - index) as f32;
            let transform = &mut self.tree.nodes[copy].transform;

            transform.anchor_min[1] = 0.0;
            transform.anchor_max[1] = 0.0;
            transform.anchored_position[1] =
                offset_min + item_height * row + item_height * transform.pivot[1];
            transform.size_delta[1] = item_height;
            self.tree.nodes[copy].is_active = true;
            self.tree.nodes[copy].target = Some(HitTarget::PopupItem(node, index));

            if let Some(toggle) = &mut self.tree.nodes[copy].toggle {
                toggle.is_on = usize::try_from(widget.option).is_ok_and(|option| option == index);
            }

            if let Some(text) = self.find_text(copy) {
                option
                    .clone_into(&mut self.tree.nodes[text].text.as_mut().expect("a text").content);
            }
        }

        self.tree.nodes[item_template].is_active = false;

        let list_height =
            UiLayout::anchor_span(&self.tree.nodes[list].transform, &dropdown_rect, 1).1;
        let extra = list_height - items_height;

        if extra > 0.0 {
            self.tree.nodes[list].transform.size_delta[1] -= extra;
        }

        let mut layout = UiLayout::new(&mut self.tree, self.setup, self.window.appearance.text());

        layout.arrange(canvas, dropdown_rect);
        layout.arrange(
            blocker,
            Rect::new(
                dropdown_rect.x - ScriptWindow::BLOCKER_REACH,
                dropdown_rect.y - ScriptWindow::BLOCKER_REACH,
                2.0 * ScriptWindow::BLOCKER_REACH,
                2.0 * ScriptWindow::BLOCKER_REACH,
            ),
        );

        vec![blocker, canvas]
    }

    fn create_empty(name: &str) -> crate::ui::UiNode {
        crate::ui::UiNode {
            name: name.to_owned(),
            parent: None,
            children: Vec::new(),
            is_active: true,
            transform: crate::style::PrefabRect {
                anchor_min: [0.0, 0.0],
                anchor_max: [1.0, 1.0],
                anchored_position: [0.0, 0.0],
                size_delta: [0.0, 0.0],
                pivot: [0.5, 0.5],
            },
            rect: Rect::default(),
            image: None,
            text: None,
            element: None,
            group: None,
            fit: [false, false],
            canvas_group: None,
            selectable: None,
            toggle: None,
            slider: None,
            scroll_rect: None,
            scrollbar: None,
            input_field: None,
            dropdown: None,
            rect_mask: None,
            has_mask: false,
            target: None,
            scroll: 0.0,
        }
    }
}
