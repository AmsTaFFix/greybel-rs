/// How the game draws: `None` runs without a graphics device; `Offscreen` has one but no window, which
/// terminal captures need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameDisplay {
    None,
    Offscreen,
}

impl GameDisplay {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Offscreen => "offscreen",
        }
    }

    /// Games with different displays run in different copies.
    pub(super) fn copy_name(self, major: &str, index: usize) -> String {
        match self {
            Self::None => format!("greyhack-game-{major}-{index}"),
            Self::Offscreen => format!("greyhack-game-{major}-offscreen-{index}"),
        }
    }
}
