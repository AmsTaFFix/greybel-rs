use std::collections::BTreeMap;
use std::sync::LazyLock;

use greyhack_text_mesh_assets::ScriptWindowStyle;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::model::GuiWidgetType;
use crate::style::{InputFieldSetup, LineType, PrefabNode, Rgba, SpriteMetrics, ThemeTarget};

/// `script-window.json` measurements extracted from the game.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSetup {
    pub canvas: CanvasSetup,
    pub window: PrefabNode,
    widgets: Vec<WidgetPrefab>,
    #[serde(deserialize_with = "WindowSetup::read_theme")]
    pub theme: BTreeMap<String, Rgba>,
    pub theme_targets: Vec<ThemeTarget>,
    pub sprites: BTreeMap<String, SpriteMetrics>,
    pub fonts: BTreeMap<String, Value>,
    #[serde(default)]
    pub quality: TextureQuality,
}

/// The game's quality levels as they affect texture sampling, and the default level.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureQuality {
    pub current_quality: usize,
    pub levels: Vec<QualityLevel>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityLevel {
    /// `AnisotropicFiltering`: 0 disabled, 1 per texture, 2 forced on.
    pub anisotropic_textures: u32,
    pub texture_limit: u32,
}

impl TextureQuality {
    /// `Texture.SetGlobalAnisotropicFilteringLimits`' defaults: forced anisotropy is at least 9 and at most 16.
    const FORCED_ANISOTROPY: (u32, u32) = (9, 16);

    #[must_use]
    pub fn anisotropy(&self, texture: u32) -> u32 {
        match self
            .levels
            .get(self.current_quality)
            .map(|level| level.anisotropic_textures)
        {
            Some(0) => 1,
            Some(2) => texture.clamp(Self::FORCED_ANISOTROPY.0, Self::FORCED_ANISOTROPY.1),
            _ => texture.max(1),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasSetup {
    pub reference_pixels_per_unit: f32,
}

#[derive(Debug, Clone, Deserialize)]
struct WidgetPrefab {
    #[serde(rename = "type")]
    kind: String,
    prefab: PrefabNode,
}

static GAME: LazyLock<WindowSetup> = LazyLock::new(|| {
    WindowSetup::from_json(ScriptWindowStyle::game_setup())
        .expect("the bundle's script-window.json reads")
});

impl WindowSetup {
    /// The setup of the game version the text-mesh bundle was extracted from.
    #[must_use]
    pub fn game() -> &'static Self {
        &GAME
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let setup: Self = serde_json::from_str(json)?;
        let kinds: Vec<&str> = setup
            .widgets
            .iter()
            .map(|widget| widget.kind.as_str())
            .collect();
        let prefab_order: Vec<&str> = GuiWidgetType::ALL
            .iter()
            .map(|kind| kind.prefab_name())
            .collect();

        if kinds != prefab_order {
            return Err(serde::de::Error::custom(format!(
                "the widget prefabs are {kinds:?}, not {prefab_order:?}"
            )));
        }

        Ok(setup)
    }

    /// `ScriptWindow.widgetPrefabs[kind]`.
    #[must_use]
    pub fn widget(&self, kind: GuiWidgetType) -> &PrefabNode {
        &self.widgets[kind as usize].prefab
    }

    /// The theme colour of `key`; `white` and `clear` are the fixed colours.
    #[must_use]
    pub fn theme_color(&self, key: &str) -> Option<Rgba> {
        match key {
            "white" => Some(Rgba::WHITE),
            "clear" => Some(Rgba::TRANSPARENT),
            _ => self.theme.get(key).copied(),
        }
    }

    /// The input field of an input, password or text area prefab.
    #[must_use]
    pub fn input_field(&self, kind: GuiWidgetType) -> InputFieldSetup {
        let field = self
            .widget(kind)
            .components
            .get("TMP_InputField")
            .cloned()
            .unwrap_or_default();
        let read_text = |name: &str| field.get(name).and_then(Value::as_str).unwrap_or_default();
        let read_flag = |name: &str| field.get(name).and_then(Value::as_bool).unwrap_or_default();
        let read = |name: &str| field.get(name).and_then(Value::as_f64).unwrap_or_default();
        let has_call = |name: &str| {
            field
                .get(name)
                .and_then(Value::as_array)
                .is_some_and(|calls| !calls.is_empty())
        };

        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Limits, rates and widths are small non-negative numbers"
        )]
        InputFieldSetup {
            line_type: match read_text("lineType") {
                "MultiLineSubmit" => LineType::MultiLineSubmit,
                "MultiLineNewline" => LineType::MultiLineNewline,
                _ => LineType::SingleLine,
            },
            character_limit: read("characterLimit").max(0.0) as usize,
            regex: (read_text("characterValidation") == "Regex")
                .then(|| read_text("regexValue").to_owned()),
            mask: (read_text("contentType") == "Password")
                .then(|| char::from_u32(read("asteriskChar") as u32).unwrap_or('*')),
            restores_on_escape: read_flag("restoreOriginalTextOnEscape"),
            selects_all_on_focus: read_flag("onFocusSelectAll"),
            caret: field
                .get("caretColor")
                .and_then(Rgba::from_unity)
                .unwrap_or(Rgba::WHITE),
            caret_width: read("caretWidth") as f32,
            caret_blink_rate: read("caretBlinkRate") as f32,
            selection: field
                .get("selectionColor")
                .and_then(Rgba::from_unity)
                .unwrap_or(Rgba::WHITE),
            has_submit: has_call("onSubmit"),
        }
    }

    fn read_theme<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, Rgba>, D::Error> {
        #[derive(Deserialize)]
        struct ThemeColor {
            r: u8,
            g: u8,
            b: u8,
            a: u8,
        }

        let colors = BTreeMap::<String, ThemeColor>::deserialize(deserializer)?;

        Ok(colors
            .into_iter()
            .map(|(key, color)| (key, Rgba::new(color.r, color.g, color.b, color.a)))
            .collect())
    }
}

impl GuiWidgetType {
    #[must_use]
    pub const fn prefab_name(self) -> &'static str {
        match self {
            Self::Label => "Label",
            Self::Button => "Button",
            Self::Input => "Input",
            Self::Password => "Password",
            Self::Checkbox => "Checkbox",
            Self::Dropdown => "Dropdown",
            Self::List => "List",
            Self::Progress => "Progress",
            Self::Row => "Row",
            Self::Column => "Column",
            Self::TextArea => "TextArea",
        }
    }
}
