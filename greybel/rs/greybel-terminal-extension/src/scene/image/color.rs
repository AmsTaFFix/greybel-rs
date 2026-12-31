use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    #[must_use]
    pub const fn from_rgba(value: u32) -> Self {
        let [r, g, b, a] = value.to_be_bytes();

        Self { r, g, b, a }
    }

    #[must_use]
    pub const fn to_rgba(self) -> u32 {
        u32::from_be_bytes([self.r, self.g, self.b, self.a])
    }

    #[must_use]
    pub fn parse_hex(hex: &str) -> Option<Self> {
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }

        let channel = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();

        Some(Self {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
            a: if hex.len() == 8 { channel(6)? } else { u8::MAX },
        })
    }

    #[must_use]
    pub fn blend_over(self, below: Self) -> Self {
        let alpha = u32::from(self.a);
        let below_alpha = u32::from(below.a) * (255 - alpha) / 255;
        let result_alpha = alpha + below_alpha;

        if result_alpha == 0 {
            return Self::TRANSPARENT;
        }

        let mix = |top: u8, bottom: u8| {
            let value = (u32::from(top) * alpha + u32::from(bottom) * below_alpha) / result_alpha;

            u8::try_from(value).unwrap_or(u8::MAX)
        };

        Self {
            r: mix(self.r, below.r),
            g: mix(self.g, below.g),
            b: mix(self.b, below.b),
            a: u8::try_from(result_alpha).unwrap_or(u8::MAX),
        }
    }

    #[must_use]
    pub fn darken(self, shade: u8) -> Self {
        let scale = |channel: u8| {
            u8::try_from((u16::from(channel) * u16::from(shade) + 127) / 255).unwrap_or(u8::MAX)
        };

        Self {
            r: scale(self.r),
            g: scale(self.g),
            b: scale(self.b),
            a: self.a,
        }
    }
}
