use std::sync::OnceLock;

use crate::Rgba;

#[derive(Debug, Clone)]
pub(crate) struct ShadedPalette {
    colors: Vec<Rgba>,
    /// Shades 0 to 254; shade 255 uses `colors` directly.
    rows: Box<[OnceLock<Box<[Rgba]>>]>,
}

impl ShadedPalette {
    pub(crate) fn new(colors: Vec<Rgba>) -> Self {
        Self {
            colors,
            rows: (0..u8::MAX).map(|_| OnceLock::new()).collect(),
        }
    }

    pub(crate) fn colors(&self) -> &[Rgba] {
        &self.colors
    }

    pub(crate) fn row(&self, shade: u8) -> &[Rgba] {
        if shade == u8::MAX {
            return &self.colors;
        }

        self.rows[usize::from(shade)].get_or_init(|| {
            self.colors
                .iter()
                .map(|color| color.darken(shade))
                .collect()
        })
    }
}

/// Cached shade rows are derived from the compared colors.
impl PartialEq for ShadedPalette {
    fn eq(&self, other: &Self) -> bool {
        self.colors == other.colors
    }
}
