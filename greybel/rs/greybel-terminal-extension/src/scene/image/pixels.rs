#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PixelIndexStorage {
    Narrow(Vec<u8>),
    Wide(Vec<u16>),
}

impl PixelIndexStorage {
    pub fn new(pixels: &[u16]) -> Self {
        if Self::needs_wide(pixels) {
            Self::Wide(pixels.to_vec())
        } else {
            Self::Narrow(pixels.iter().map(|&pixel| Self::narrow(pixel)).collect())
        }
    }

    pub fn needs_wide(pixels: &[u16]) -> bool {
        pixels.iter().any(|&pixel| Self::is_wide_index(pixel))
    }

    pub const fn is_wide_index(index: u16) -> bool {
        index > u8::MAX as u16
    }

    pub const fn is_wide(&self) -> bool {
        matches!(self, Self::Wide(_))
    }

    /// Bytes per index.
    pub const fn index_memory(is_wide: bool) -> usize {
        if is_wide {
            size_of::<u16>()
        } else {
            size_of::<u8>()
        }
    }

    pub fn widen(&mut self) {
        if let Self::Narrow(indices) = self {
            *self = Self::Wide(indices.iter().copied().map(u16::from).collect());
        }
    }

    pub fn get(&self, pixel: usize) -> u16 {
        match self {
            Self::Narrow(indices) => u16::from(indices[pixel]),
            Self::Wide(indices) => indices[pixel],
        }
    }

    pub fn set(&mut self, pixel: usize, index: u16) {
        match self {
            Self::Narrow(indices) => indices[pixel] = Self::narrow(index),
            Self::Wide(indices) => indices[pixel] = index,
        }
    }

    pub fn replace(&mut self, pixels: &[u16]) {
        match self {
            Self::Narrow(indices) => {
                for (index, &pixel) in indices.iter_mut().zip(pixels) {
                    *index = Self::narrow(pixel);
                }
            }
            Self::Wide(indices) => indices.copy_from_slice(pixels),
        }
    }

    pub fn for_each(&self, mut visit: impl FnMut(usize, u16)) {
        match self {
            Self::Narrow(indices) => {
                for (pixel, &index) in indices.iter().enumerate() {
                    visit(pixel, u16::from(index));
                }
            }
            Self::Wide(indices) => {
                for (pixel, &index) in indices.iter().enumerate() {
                    visit(pixel, index);
                }
            }
        }
    }

    fn narrow(index: u16) -> u8 {
        debug_assert!(!Self::is_wide_index(index), "a narrow index below 256");

        u8::try_from(index).unwrap_or(u8::MAX)
    }
}
