use greyhack_terminal_text::RgbaImage;

pub(crate) struct Placement {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Placement {
    pub(crate) fn draw(&self, source: &RgbaImage, target: &mut RgbaImage) {
        let span = |index: u32, size: u32, source_size: u32| {
            let scale = |index: u32| {
                u32::try_from(u64::from(index) * u64::from(source_size) / u64::from(size))
                    .unwrap_or(source_size)
            };
            let start = scale(index);

            start..scale(index + 1).max(start + 1).min(source_size)
        };

        for row in 0..self.height {
            let rows = span(row, self.height, source.height);

            for column in 0..self.width {
                let columns = span(column, self.width, source.width);
                let mut sums = [0u64; 4];
                let mut count = 0u64;

                for source_row in rows.clone() {
                    for source_column in columns.clone() {
                        let offset = ((source_row * source.width + source_column) * 4) as usize;

                        for (sum, &value) in sums.iter_mut().zip(&source.rgba[offset..offset + 4]) {
                            *sum += u64::from(value);
                        }

                        count += 1;
                    }
                }

                let offset = (((self.top + row) * target.width + self.left + column) * 4) as usize;

                for (channel, sum) in sums.iter().enumerate() {
                    target.rgba[offset + channel] =
                        u8::try_from(sum / count.max(1)).unwrap_or(u8::MAX);
                }
            }
        }
    }
}
