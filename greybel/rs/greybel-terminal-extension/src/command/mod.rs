mod error;

pub use error::CommandError;

use crate::Command;

include!(concat!(env!("OUT_DIR"), "/drawing.rs"));

impl Command {
    const NAMES: [&'static str; 64] = [
        "hello",
        "size",
        "text_size",
        "resize",
        "maximize",
        "restore",
        "move",
        "title",
        "dock",
        "remove_lines",
        "replace_line",
        "scroll_lock",
        "begin",
        "commit",
        "palette",
        "image",
        "frame",
        "patch",
        "fill",
        "blit",
        "columns",
        "spans",
        "lines",
        "destroy_image",
        "scene",
        "scene_area",
        "camera",
        "show",
        "destroy_scene",
        "sprite",
        "rectangle",
        "circle",
        "polygon",
        "segment",
        "text",
        "tilemap",
        "place",
        "rotate",
        "scale",
        "order",
        "tint",
        "visibility",
        "set_sprite",
        "set_text",
        "set_tiles",
        "destroy_object",
        "fade",
        "flash",
        "level_camera",
        "wall",
        "plane",
        "billboard",
        "background",
        "light",
        "place_batch",
        "level_place_batch",
        "mesh",
        "space_place_batch",
        "pivot",
        "shaded_image",
        "image_offset",
        "layer",
        "scroll",
        "set_snapshot_sections",
    ];

    #[must_use]
    pub const fn index(&self) -> u32 {
        match self {
            Self::Hello { .. } => 0,
            Self::Size { .. } => 1,
            Self::TextSize { .. } => 2,
            Self::Resize { .. } => 3,
            Self::Maximize => 4,
            Self::Restore => 5,
            Self::Move { .. } => 6,
            Self::Title { .. } => 7,
            Self::Dock { .. } => 8,
            Self::RemoveLines { .. } => 9,
            Self::ReplaceLine { .. } => 10,
            Self::ScrollLock { .. } => 11,
            Self::Begin { .. } => 12,
            Self::Commit { .. } => 13,
            Self::Palette { .. } => 14,
            Self::Image { .. } => 15,
            Self::Frame { .. } => 16,
            Self::Patch { .. } => 17,
            Self::Fill { .. } => 18,
            Self::Blit { .. } => 19,
            Self::ColumnBatch { .. } => 20,
            Self::SpanBatch { .. } => 21,
            Self::LineBatch { .. } => 22,
            Self::DestroyImage { .. } => 23,
            Self::Scene { .. } => 24,
            Self::SceneArea { .. } => 25,
            Self::Camera { .. } => 26,
            Self::Show => 27,
            Self::DestroyScene => 28,
            Self::Sprite { .. } => 29,
            Self::Rectangle { .. } => 30,
            Self::Circle { .. } => 31,
            Self::Polygon { .. } => 32,
            Self::Segment { .. } => 33,
            Self::Text { .. } => 34,
            Self::Tilemap { .. } => 35,
            Self::Place { .. } => 36,
            Self::Rotate { .. } => 37,
            Self::Scale { .. } => 38,
            Self::Order { .. } => 39,
            Self::Tint { .. } => 40,
            Self::Visibility { .. } => 41,
            Self::SetSprite { .. } => 42,
            Self::SetText { .. } => 43,
            Self::SetTiles { .. } => 44,
            Self::DestroyObject { .. } => 45,
            Self::Fade { .. } => 46,
            Self::Flash { .. } => 47,
            Self::LevelCamera { .. } => 48,
            Self::Wall { .. } => 49,
            Self::Plane { .. } => 50,
            Self::Billboard { .. } => 51,
            Self::Background { .. } => 52,
            Self::Light { .. } => 53,
            Self::PlaceBatch { .. } => 54,
            Self::LevelPlaceBatch { .. } => 55,
            Self::Mesh { .. } => 56,
            Self::SpacePlaceBatch { .. } => 57,
            Self::Pivot { .. } => 58,
            Self::ShadedImage { .. } => 59,
            Self::ImageOffset { .. } => 60,
            Self::Layer { .. } => 61,
            Self::Scroll { .. } => 62,
            Self::SetSnapshotSections { .. } => 63,
        }
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        Self::NAMES[self.index() as usize]
    }

    #[must_use]
    pub fn find_name(index: u32) -> Option<&'static str> {
        usize::try_from(index)
            .ok()
            .and_then(|index| Self::NAMES.get(index).copied())
    }

    /// Terminal output must precede these commands.
    #[must_use]
    pub const fn is_text_change(&self) -> bool {
        matches!(self, Self::RemoveLines { .. } | Self::ReplaceLine { .. })
    }

    /// Transaction buffer bytes: 2 per pixel, tile, shade or UTF-16 unit; 4 per item of other numeric lists.
    #[must_use]
    pub fn memory(&self) -> usize {
        const PIXEL: usize = 2;
        const NUMBER: usize = 4;

        match self {
            Self::Palette { colors, .. } => colors.len() * NUMBER,
            Self::Frame { pixels, .. }
            | Self::Patch { pixels, .. }
            | Self::Image { pixels, .. } => pixels.len() * PIXEL,
            Self::ShadedImage {
                pixels,
                shades,
                blends,
                ..
            } => (pixels.len() + shades.len()) * PIXEL + blends.len() * 2 * NUMBER,
            Self::Tilemap { tiles, .. } | Self::SetTiles { tiles, .. } => tiles.len() * PIXEL,
            Self::ColumnBatch { columns, .. } => columns.len() * 7 * NUMBER,
            Self::SpanBatch { spans, .. } => spans.len() * 8 * NUMBER,
            Self::LineBatch { lines, .. } => lines.len() * 5 * NUMBER,
            Self::Polygon { points, .. } | Self::Plane { points, .. } => points.len() * 2 * NUMBER,
            Self::PlaceBatch { places } => places.len() * 4 * NUMBER,
            Self::LevelPlaceBatch { places } => places.len() * 4 * NUMBER,
            Self::SpacePlaceBatch { places } => places.len() * 7 * NUMBER,
            Self::Mesh {
                vertices,
                triangles,
                ..
            } => (vertices.len() * 5 + triangles.len() * 3) * NUMBER,
            Self::Text { text, .. } | Self::SetText { text, .. } => {
                text.encode_utf16().count() * PIXEL
            }
            _ => 0,
        }
    }

    /// Requests are transported through `user_input`; its return text contains the response.
    #[must_use]
    pub const fn is_request(&self) -> bool {
        matches!(
            self,
            Self::Hello { .. } | Self::Size { .. } | Self::TextSize { .. } | Self::Commit { .. }
        )
    }
}
