use greyhack_terminal_text::RgbaImage;

use crate::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameChange {
    pub pixel_count: u64,
    pub total_count: u64,
    /// First and last pixel row with a difference.
    pub rows: Option<(u32, u32)>,
}

impl FrameChange {
    /// Channel differences up to this value count as equal, which absorbs rounding between captures.
    const TOLERANCE: u8 = 2;

    pub fn measure(previous: &RgbaImage, next: &RgbaImage) -> Option<Self> {
        if (previous.width, previous.height) != (next.width, next.height) {
            return None;
        }

        let width = previous.width as usize;
        let mut pixel_count = 0;
        let mut rows: Option<(u32, u32)> = None;

        for (index, (previous_pixel, next_pixel)) in previous
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(next.rgba.as_chunks::<4>().0)
            .enumerate()
        {
            let is_change = previous_pixel
                .iter()
                .zip(next_pixel)
                .take(3)
                .any(|(a, b)| a.abs_diff(*b) > Self::TOLERANCE);

            if is_change {
                let row = u32::try_from(index / width.max(1)).unwrap_or(u32::MAX);

                pixel_count += 1;
                rows = Some(rows.map_or((row, row), |(first, _)| (first, row)));
            }
        }

        Some(Self {
            pixel_count,
            total_count: u64::from(previous.width) * u64::from(previous.height),
            rows,
        })
    }

    /// `Show` of a changed scene changes `region_layout`.
    pub fn is_flicker(&self, previous: &Frame, next: &Frame) -> bool {
        self.pixel_count > 0
            && previous.image.is_some()
            && next.image.is_some()
            && previous.rich_lines == next.rich_lines
            && previous.region_layout == next.region_layout
    }

    pub fn share(&self) -> f64 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a share of image pixels needs no integer precision"
        )]
        let share = self.pixel_count as f64 / self.total_count.max(1) as f64;

        share
    }
}
