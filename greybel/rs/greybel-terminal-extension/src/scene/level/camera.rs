use crate::Rgba;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelSettings {
    pub camera: LevelCamera,
    /// World units; 0 without a fade.
    pub fade_distance: f64,
    pub fade_level: u8,
    pub flash: Rgba,
}

/// Position is in world units; angle, pitch and field of view are in degrees, with positive pitch upward.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelCamera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f64,
    pub pitch: f64,
    pub field_of_view: f64,
    /// Vertical projection offset in scene pixels; positive values move down.
    pub shift: f64,
}

impl LevelSettings {
    pub const DEFAULT: Self = Self {
        camera: LevelCamera {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            angle: 0.0,
            pitch: 0.0,
            field_of_view: 90.0,
            shift: 0.0,
        },
        fade_distance: 0.0,
        fade_level: 0,
        flash: Rgba::TRANSPARENT,
    };
}
