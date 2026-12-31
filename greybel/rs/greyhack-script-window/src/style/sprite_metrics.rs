use serde::Deserialize;

/// A sprite as numbers measured from its pixels: size and slicing border, the box of its opaque pixels, and for a
/// sliced sprite the colours from each edge inward through the border with the transparent inset of each corner row.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpriteMetrics {
    /// The texels around the pixels the sprite packs: its fractional texture rect rounded out.
    pub size: [u32; 2],
    /// The sprite's full rectangle, with the transparent margins the packing trimmed.
    pub rect: Option<[f32; 2]>,
    /// Where the packed pixels sit in the full rectangle, from its bottom left.
    pub texture_offset: Option<[f32; 2]>,
    /// Left, bottom, right, top, in sprite pixels.
    pub border: [f32; 4],
    pub pixels_per_unit: f32,
    pub opaque_rect: Option<[u32; 4]>,
    pub color: Option<[u8; 4]>,
    #[serde(default)]
    pub edge_top: Vec<[u8; 4]>,
    #[serde(default)]
    pub edge_bottom: Vec<[u8; 4]>,
    #[serde(default)]
    pub edge_left: Vec<[u8; 4]>,
    #[serde(default)]
    pub edge_right: Vec<[u8; 4]>,
    pub center: Option<[u8; 4]>,
    pub center_top: Option<[u8; 4]>,
    pub center_bottom: Option<[u8; 4]>,
    #[serde(default)]
    pub corner_insets: Vec<u32>,
    /// The texture rectangle's size in fractional texels, as UVs take it.
    #[serde(default)]
    pub texture_size: Option<[f32; 2]>,
    /// Where the texture rectangle starts in its texture, from the bottom left, in fractional texels.
    #[serde(default)]
    pub texture_position: Option<[f32; 2]>,
    /// The sprite's texture: size, mip levels and import settings.
    #[serde(default)]
    pub texture: Option<TextureSettings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureSettings {
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
    /// `FilterMode`: 0 point, 1 bilinear, 2 trilinear.
    pub filter_mode: u32,
    pub mip_bias: f32,
    pub anisotropy: u32,
}

impl SpriteMetrics {
    /// `DataUtility.GetPadding`: the trimmed margins left, bottom, right and top, in sprite pixels.
    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "Sprite sizes are small")]
    pub fn padding(&self) -> [f32; 4] {
        let [width, height] = self
            .texture_size
            .unwrap_or_else(|| self.size.map(|size| size as f32));
        let [full_width, full_height] = self.rect.unwrap_or([width, height]);
        let [left, bottom] = self.texture_offset.unwrap_or_default();

        [
            left,
            bottom,
            (full_width - width - left).max(0.0),
            (full_height - height - bottom).max(0.0),
        ]
    }

    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "Sprite sizes are small")]
    pub fn texel_size(&self) -> [f32; 2] {
        self.texture_size
            .unwrap_or_else(|| self.size.map(|size| size as f32))
    }

    /// Where the texture rectangle starts in the texels of `size`, from their top left.
    #[must_use]
    pub fn texture_origin(&self) -> [f32; 2] {
        let Some([x, y]) = self.texture_position else {
            return [0.0, 0.0];
        };
        let [_, height] = self.texel_size();

        [x - x.floor(), (y + height).ceil() - (y + height)]
    }

    /// The slicing border inside the packed pixels: the sprite's border less the trimmed margins.
    #[must_use]
    pub fn texture_border(&self) -> [f32; 4] {
        let padding = self.padding();

        std::array::from_fn(|side| (self.border[side] - padding[side]).max(0.0))
    }
}
