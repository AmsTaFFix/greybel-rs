use serde::{Deserialize, Serialize};

/// A rectangle in window units (Unity UI pixels at scale 1), from the window's top left corner, y down.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A `RectTransform` inside its parent, as Unity stores it: anchors as shares of the parent from its bottom left
/// corner, and the corners' offsets from the anchors, y up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectAnchor {
    pub anchor_min: [f32; 2],
    pub anchor_max: [f32; 2],
    pub offset_min: [f32; 2],
    pub offset_max: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Padding {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Rect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    #[must_use]
    pub fn contains(&self, point: [f32; 2]) -> bool {
        point[0] >= self.x
            && point[0] < self.right()
            && point[1] >= self.y
            && point[1] < self.bottom()
    }

    #[must_use]
    pub fn intersect(&self, other: &Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);

        Self::new(
            x,
            y,
            (self.right().min(other.right()) - x).max(0.0),
            (self.bottom().min(other.bottom()) - y).max(0.0),
        )
    }

    #[must_use]
    pub fn inset(&self, padding: &Padding) -> Self {
        Self::new(
            self.x + padding.left,
            self.y + padding.top,
            (self.width - padding.left - padding.right).max(0.0),
            (self.height - padding.top - padding.bottom).max(0.0),
        )
    }

    #[must_use]
    pub fn offset(&self, x: f32, y: f32) -> Self {
        Self::new(self.x + x, self.y + y, self.width, self.height)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

impl RectAnchor {
    pub const STRETCH: Self = Self::stretch(0.0, 0.0, 0.0, 0.0);

    #[must_use]
    pub const fn stretch(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            anchor_min: [0.0, 0.0],
            anchor_max: [1.0, 1.0],
            offset_min: [left, bottom],
            offset_max: [-right, -top],
        }
    }

    /// A fixed size at a point of the parent given as shares from its bottom left corner, moved by `offset` (y up).
    #[must_use]
    pub const fn point(
        anchor: [f32; 2],
        pivot: [f32; 2],
        size: [f32; 2],
        offset: [f32; 2],
    ) -> Self {
        let left = offset[0] - size[0] * pivot[0];
        let bottom = offset[1] - size[1] * pivot[1];

        Self {
            anchor_min: anchor,
            anchor_max: anchor,
            offset_min: [left, bottom],
            offset_max: [left + size[0], bottom + size[1]],
        }
    }

    #[must_use]
    pub fn place(&self, parent: &Rect) -> Rect {
        let left = parent.x + self.anchor_min[0] * parent.width + self.offset_min[0];
        let right = parent.x + self.anchor_max[0] * parent.width + self.offset_max[0];
        let top = parent.y + (1.0 - self.anchor_max[1]) * parent.height - self.offset_max[1];
        let bottom = parent.y + (1.0 - self.anchor_min[1]) * parent.height - self.offset_min[1];

        Rect::new(left, top, right - left, bottom - top)
    }
}

impl Padding {
    #[must_use]
    pub const fn new(left: f32, right: f32, top: f32, bottom: f32) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }

    #[must_use]
    pub const fn uniform(value: f32) -> Self {
        Self::new(value, value, value, value)
    }

    #[must_use]
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    #[must_use]
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}
