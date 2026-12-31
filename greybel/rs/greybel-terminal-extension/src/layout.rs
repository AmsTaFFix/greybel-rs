use std::sync::Arc;

use serde::Serialize;

use crate::{DockSide, SceneFrame};

#[derive(Debug, Clone, PartialEq)]
pub struct RegionLayout {
    pub dock: DockSide,
    pub scene: Option<Arc<SceneFrame>>,
    /// `fit_to` centers the scene within this height rather than its bottom edge.
    pub region_height: Option<f32>,
}

/// Region and text-area bounds in UI pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text_y: f32,
    pub text_height: f32,
}

/// Terminal dimensions in UI pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TerminalSize {
    pub width: u32,
    pub height: u32,
}

impl Default for RegionLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl RegionLayout {
    /// Height of the region's collapse bar in UI pixels.
    pub const BAR_HEIGHT: f32 = 16.0;
    /// One 24-pixel line plus the terminal's 10-pixel bottom padding, in UI pixels.
    pub const MIN_TEXT_HEIGHT: f32 = 34.0;

    #[must_use]
    pub const fn new() -> Self {
        Self {
            dock: DockSide::Top,
            scene: None,
            region_height: None,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.scene.is_none()
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn region(&self, window: TerminalSize) -> Region {
        self.region_for(window.width as f32, window.height as f32)
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn region_for(&self, width: f32, height: f32) -> Region {
        let Some(scene) = &self.scene else {
            return Region {
                y: 0.0,
                width,
                height: 0.0,
                text_y: 0.0,
                text_height: height,
            };
        };
        let limit = (height - Self::MIN_TEXT_HEIGHT - Self::BAR_HEIGHT).max(0.0);
        let region_height = self
            .region_height
            .unwrap_or(scene.area.y as f32 + scene.area.height as f32 * scene.scale)
            .clamp(0.0, limit);
        let text_height = (height - region_height - Self::BAR_HEIGHT).max(0.0);
        let (y, text_y) = match self.dock {
            DockSide::Top => (0.0, region_height + Self::BAR_HEIGHT),
            DockSide::Bottom => (height - region_height, 0.0),
        };

        Region {
            y,
            width,
            height: region_height,
            text_y,
            text_height,
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "Terminal coordinates use f32 UI pixels"
    )]
    #[must_use]
    pub fn fit_to(&self, width: f32, height: f32) -> Self {
        let Some(scene) = &self.scene else {
            return self.clone();
        };
        let right = scene.area.x as f32 + scene.area.width as f32 * scene.scale;
        let bottom = scene.area.y as f32 + scene.area.height as f32 * scene.scale;
        let limit = (height - Self::MIN_TEXT_HEIGHT - Self::BAR_HEIGHT).max(0.0);
        let factor =
            (width / right.max(f32::MIN_POSITIVE)).min(limit / bottom.max(f32::MIN_POSITIVE));

        if factor >= 1.0 {
            return self.clone();
        }

        let region_height = bottom.clamp(0.0, limit);
        let shift_x = ((width - right * factor) / 2.0).floor().max(0.0);
        let shift_y = ((region_height - bottom * factor) / 2.0).floor().max(0.0);

        Self {
            dock: self.dock,
            scene: Some(Arc::new(scene.fit(factor, shift_x, shift_y))),
            region_height: Some(region_height),
        }
    }

    #[must_use]
    pub fn collapsed_region_for(&self, width: f32, height: f32) -> Region {
        if self.scene.is_none() {
            return self.region_for(width, height);
        }

        let text_height = (height - Self::BAR_HEIGHT).max(0.0);
        let (y, text_y) = match self.dock {
            DockSide::Top => (0.0, Self::BAR_HEIGHT),
            DockSide::Bottom => (height, 0.0),
        };

        Region {
            y,
            width,
            height: 0.0,
            text_y,
            text_height,
        }
    }
}

impl Region {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Window sizes are positive and within the terminal size limit"
    )]
    #[must_use]
    pub fn text_size(&self) -> TerminalSize {
        TerminalSize::new(self.width.round() as u32, self.text_height.round() as u32)
    }
}

impl TerminalSize {
    pub const DEFAULT: Self = Self::new(1000, 600);
    pub const LIMIT: u32 = 4000;

    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width: Self::clamp(width),
            height: Self::clamp(height),
        }
    }

    #[must_use]
    pub fn format(self) -> String {
        format!("{}x{}", self.width, self.height)
    }

    const fn clamp(value: u32) -> u32 {
        if value == 0 {
            1
        } else if value > Self::LIMIT {
            Self::LIMIT
        } else {
            value
        }
    }
}
