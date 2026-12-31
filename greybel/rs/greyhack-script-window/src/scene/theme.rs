use crate::model::GuiWidgetType;
use crate::scene::SceneBuilder;
use crate::style::{Rgba, ThemeCondition, ThemeTarget};
use crate::ui::UiId;

impl SceneBuilder<'_> {
    pub(crate) fn apply_theme(
        &mut self,
        root: UiId,
        prefab: &str,
        matches_condition: impl Fn(ThemeCondition) -> bool,
    ) {
        let setup = self.setup;

        for target in setup
            .theme_targets
            .iter()
            .filter(|target| target.prefab == prefab && matches_condition(target.condition))
        {
            let Some(color) = setup.theme_color(&target.key) else {
                continue;
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "The alpha is a share from 0 to 1"
            )]
            let color = target.alpha.map_or(color, |alpha| {
                color.with_alpha((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
            });

            if let Some(node) = self.tree.find(root, &target.path) {
                self.set_target_color(node, target, color);
            }
        }
    }

    /// `ScriptWindow.SetColors`' own loop gives checkboxes and dropdowns their themed `selectedColor`; a widget it
    /// didn't reach retains the prefab's.
    pub(crate) fn reset_own_theme(
        &mut self,
        prefab: &crate::style::PrefabNode,
        root: UiId,
        kind: GuiWidgetType,
    ) {
        let setup = self.setup;

        for target in setup.theme_targets.iter().filter(|target| {
            target.prefab == kind.prefab_name()
                && target.condition == ThemeCondition::Standard
                && target.property == "colors.selectedColor"
                && kind != GuiWidgetType::Button
        }) {
            let original = prefab
                .find(&target.path)
                .and_then(|node| node.component(&target.component))
                .and_then(|component| component.get("colors"))
                .and_then(|colors| colors.get("selectedColor"))
                .and_then(Rgba::from_unity);

            if let (Some(node), Some(color)) = (self.tree.find(root, &target.path), original) {
                self.set_target_color(node, target, color);
            }
        }
    }

    fn set_target_color(&mut self, node: UiId, target: &ThemeTarget, color: Rgba) {
        let ui = &mut self.tree.nodes[node];

        match (target.component.as_str(), target.property.as_str()) {
            ("Image", "color") => {
                if let Some(image) = &mut ui.image {
                    image.color = color;
                }
            }
            ("TextMeshProUGUI", "fontColor") | ("Text", "color") => {
                if let Some(text) = &mut ui.text {
                    text.style.color = color;
                }
            }
            (_, property) if property.starts_with("colors.") => {
                if let Some(selectable) = &mut ui.selectable {
                    selectable.colors.set(property, color);
                }
            }
            _ => {}
        }
    }
}
