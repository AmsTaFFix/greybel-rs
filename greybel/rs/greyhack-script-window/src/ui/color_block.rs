use crate::style::Rgba;

/// A `Selectable`'s `ColorBlock`: its normal, highlighted, pressed, selected and disabled colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorBlock {
    pub normal: Rgba,
    pub highlight: Rgba,
    pub press: Rgba,
    pub selection: Rgba,
    pub inactive: Rgba,
    pub multiplier: f32,
}

impl ColorBlock {
    pub const UNITY_DEFAULT: Self = Self {
        normal: Rgba::WHITE,
        highlight: Rgba::new(245, 245, 245, 255),
        press: Rgba::new(200, 200, 200, 255),
        selection: Rgba::new(245, 245, 245, 255),
        inactive: Rgba::new(200, 200, 200, 128),
        multiplier: 1.0,
    };

    /// The colour of a property such as `colors.selectedColor`.
    pub(crate) fn set(&mut self, property: &str, color: Rgba) {
        match property {
            "colors.normalColor" => self.normal = color,
            "colors.highlightedColor" => self.highlight = color,
            "colors.pressedColor" => self.press = color,
            "colors.selectedColor" => self.selection = color,
            "colors.disabledColor" => self.inactive = color,
            _ => {}
        }
    }
}
