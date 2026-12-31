use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use text_mesh_core::Color;

/// A Unity `Color32`, written as `#RRGGBBAA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255, 255);

    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// `ColorUtility.TryParseHtmlString` for `#RGB`, `#RRGGBB`, `#RGBA` and `#RRGGBBAA`; the script side only lets
    /// `#` and six hex digits through.
    #[must_use]
    pub fn parse_html(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;

        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }

        let nibble = |index: usize| u8::from_str_radix(&digits[index..=index], 16).ok();
        let byte = |index: usize| u8::from_str_radix(&digits[index..index + 2], 16).ok();

        match digits.len() {
            3 | 4 => {
                let channel = |index: usize| nibble(index).map(|value| value * 17);

                Some(Self::new(
                    channel(0)?,
                    channel(1)?,
                    channel(2)?,
                    if digits.len() == 4 { channel(3)? } else { 255 },
                ))
            }
            6 | 8 => Some(Self::new(
                byte(0)?,
                byte(2)?,
                byte(4)?,
                if digits.len() == 8 { byte(6)? } else { 255 },
            )),
            _ => None,
        }
    }

    /// A Unity `Color` as the extractor writes it: `{r, g, b, a}` from 0 to 1.
    #[must_use]
    pub fn from_unity(value: &serde_json::Value) -> Option<Self> {
        let channel = |name: &str| {
            value
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .map(|channel| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "Unity colours are single-precision"
                    )]
                    Self::to_byte(channel as f32)
                })
        };

        Some(Self::new(
            channel("r")?,
            channel("g")?,
            channel("b")?,
            channel("a")?,
        ))
    }

    /// The colours multiplied channel by channel, as a `CanvasRenderer` tints its graphic.
    #[must_use]
    pub fn multiply(self, other: Self) -> Self {
        let channel = |left: u8, right: u8| {
            Self::to_byte(f32::from(left) / 255.0 * (f32::from(right) / 255.0))
        };

        Self::new(
            channel(self.r, other.r),
            channel(self.g, other.g),
            channel(self.b, other.b),
            channel(self.a, other.a),
        )
    }

    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// `Color.Lerp(self, other, amount)` on 0–1 channels, stored back as bytes.
    #[must_use]
    pub fn lerp(self, other: Self, amount: f32) -> Self {
        let channel = |from: u8, to: u8| {
            let value = f32::from(from) + (f32::from(to) - f32::from(from)) * amount;

            Self::to_byte(value / 255.0)
        };

        Self::new(
            channel(self.r, other.r),
            channel(self.g, other.g),
            channel(self.b, other.b),
            channel(self.a, other.a),
        )
    }

    /// The colour a `Selectable`'s transition gives its target graphic: the graphic's colour times the tint times the
    /// block's multiplier, clamped.
    #[must_use]
    pub fn tint(self, tint: Self, multiplier: f32) -> Self {
        let channel = |base: u8, tint: u8| {
            Self::to_byte(f32::from(base) / 255.0 * (f32::from(tint) / 255.0 * multiplier).min(1.0))
        };

        Self::new(
            channel(self.r, tint.r),
            channel(self.g, tint.g),
            channel(self.b, tint.b),
            channel(self.a, tint.a),
        )
    }

    #[must_use]
    pub fn fade(self, alpha: f32) -> Self {
        Self {
            a: Self::to_byte(f32::from(self.a) / 255.0 * alpha),
            ..self
        }
    }

    #[must_use]
    pub const fn to_color(self) -> Color {
        Color::new(self.r, self.g, self.b, self.a)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The channel is clamped to 0–1 before it is scaled to a byte"
    )]
    fn to_byte(value: f32) -> u8 {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "#{:02X}{:02X}{:02X}{:02X}",
            self.r, self.g, self.b, self.a
        )
    }
}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;

        Self::parse_html(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("{text} is no #RRGGBBAA colour")))
    }
}
