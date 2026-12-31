use super::SceneModel;
use crate::{CommandError, ObjectContent, Placement, Point, Rgba, SceneRectangle};

/// Matches the message hook's limits.
impl SceneModel {
    pub const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
    pub const OBJECT_LIMIT: usize = 4096;
    pub const OBJECT_SCALE_LIMIT: f64 = 64.0;
    pub const PALETTE_LIMIT: usize = 4096;
    pub const POINT_LIMIT: usize = 64;
    /// Positions, sizes and texel offsets in scene pixels or world units.
    pub const POSITION_LIMIT: f64 = 65_536.0;
    /// Scene scale in UI pixels per scene pixel.
    pub const SCALE_LIMIT: f64 = 16.0;
    pub const SCALE_MINIMUM: f64 = 1.0 / 256.0;
    pub const SCENE_PIXEL_MEMORY: usize = size_of::<Rgba>();
    pub const SCROLL_LIMIT: f64 = 64.0;
    pub const SIZE_LIMIT: u32 = 1024;
    pub const TEXT_LIMIT: usize = 256;
    pub const TEXT_SIZE_LIMIT: u32 = 128;
    pub const TEXT_SIZE_MINIMUM: u32 = 4;
    pub const TILE_LIMIT: u32 = 256;
    pub const TRIANGLE_LIMIT: u64 = 20_000;

    pub(super) fn check_tile_count(tiles: &[u16], count: usize) -> Result<(), CommandError> {
        if tiles.len() != count {
            return Err(CommandError::TileCount {
                target: count,
                actual: tiles.len(),
            });
        }

        Ok(())
    }

    pub(super) fn check_text(text: &str) -> Result<(), CommandError> {
        let length = text.encode_utf16().count();

        if length > Self::TEXT_LIMIT {
            return Err(CommandError::TextLength(length));
        }

        Ok(())
    }

    pub(super) fn check_placement(placement: &Placement) -> Result<(), CommandError> {
        Self::check_position(placement.x)?;
        Self::check_position(placement.y)?;
        Self::check_angle(placement.rotation)?;
        Self::check_scale(placement.scale_x)?;

        Self::check_scale(placement.scale_y)
    }

    pub(super) fn check_polygon(points: &[Point]) -> Result<(), CommandError> {
        if points.len() < 3 || points.len() > Self::POINT_LIMIT {
            return Err(CommandError::PointCount(points.len()));
        }

        for point in points {
            Self::check_point(*point)?;
        }

        ObjectContent::check_convexity(points)
    }

    pub(super) fn check_point(point: Point) -> Result<(), CommandError> {
        Self::check_position(point.x)?;

        Self::check_position(point.y)
    }

    pub(super) fn check_extent(value: f64) -> Result<(), CommandError> {
        if !(0.0..=Self::POSITION_LIMIT).contains(&value) {
            return Err(CommandError::Extent(value));
        }

        Ok(())
    }

    pub(super) fn check_position(value: f64) -> Result<(), CommandError> {
        if !(-Self::POSITION_LIMIT..=Self::POSITION_LIMIT).contains(&value) {
            return Err(CommandError::Position(value));
        }

        Ok(())
    }

    pub(super) fn check_angle(value: f64) -> Result<(), CommandError> {
        if !value.is_finite() {
            return Err(CommandError::Angle(value));
        }

        Ok(())
    }

    pub(super) fn check_scale(value: f64) -> Result<(), CommandError> {
        if !(Self::SCALE_MINIMUM..=Self::OBJECT_SCALE_LIMIT).contains(&value.abs()) {
            return Err(CommandError::ObjectScale(value));
        }

        Ok(())
    }

    pub(super) fn check_scroll(value: f64) -> Result<(), CommandError> {
        if !(-Self::SCROLL_LIMIT..=Self::SCROLL_LIMIT).contains(&value) {
            return Err(CommandError::Scroll(value));
        }

        Ok(())
    }

    pub(super) fn check_shift(shift: f64, height: u32) -> Result<(), CommandError> {
        let limit = f64::from(height);

        if !(-limit..=limit).contains(&shift) {
            return Err(CommandError::Shift { shift, height });
        }

        Ok(())
    }

    pub(super) fn check_scene_area(area: SceneRectangle, scale: f64) -> Result<(), CommandError> {
        Self::check_position(area.x)?;
        Self::check_position(area.y)?;
        Self::check_size(area.width, area.height)?;

        if !(Self::SCALE_MINIMUM..=Self::SCALE_LIMIT).contains(&scale) {
            return Err(CommandError::Scale(scale));
        }

        Ok(())
    }

    pub(super) fn check_size(width: u32, height: u32) -> Result<(), CommandError> {
        if width == 0 || height == 0 || width > Self::SIZE_LIMIT || height > Self::SIZE_LIMIT {
            return Err(CommandError::Size { width, height });
        }

        Ok(())
    }

    pub(super) fn check_memory(
        &self,
        addition: usize,
        replacement: usize,
    ) -> Result<(), CommandError> {
        if self.memory() - replacement + addition > Self::MEMORY_LIMIT {
            return Err(CommandError::MemoryLimit(Self::MEMORY_LIMIT));
        }

        Ok(())
    }

    pub(super) fn compute_scene_memory(area: SceneRectangle) -> usize {
        area.width as usize * area.height as usize * Self::SCENE_PIXEL_MEMORY
    }
}
