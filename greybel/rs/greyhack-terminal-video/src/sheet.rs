use greyhack_terminal_text::RgbaImage;

use crate::label::Label;
use crate::placement::Placement;

pub struct ContactSheet<'a> {
    cells: &'a [(String, RgbaImage)],
}

impl<'a> ContactSheet<'a> {
    const BACKGROUND: [u8; 4] = [16, 20, 24, 255];
    const COLUMN_LIMIT: usize = 4;
    const GAP: u32 = 8;
    const MAX_WIDTH: u32 = 1600;

    pub const fn new(cells: &'a [(String, RgbaImage)]) -> Self {
        Self { cells }
    }

    #[must_use]
    pub fn compose(&self) -> RgbaImage {
        let cells = self.cells;
        let Some((_, first)) = cells.first() else {
            return RgbaImage {
                width: 1,
                height: 1,
                rgba: Self::BACKGROUND.to_vec(),
            };
        };
        let count = u32::try_from(cells.len()).unwrap_or(u32::MAX);
        let columns = Self::count_columns(cells.len());
        let rows = count.div_ceil(columns);
        let available_width = Self::MAX_WIDTH - Self::GAP * (columns + 1);
        let cell_width = first.width.min(available_width / columns).max(1);
        let cell_height = (u64::from(first.height) * u64::from(cell_width)
            / u64::from(first.width))
        .try_into()
        .unwrap_or(u32::MAX)
        .max(1);
        let row_height = cell_height + Label::height();
        let width = columns * cell_width + Self::GAP * (columns + 1);
        let height = rows * row_height + Self::GAP * (rows + 1);
        let mut sheet = RgbaImage {
            width,
            height,
            rgba: Self::BACKGROUND.repeat((width * height) as usize),
        };

        for (index, (label, image)) in (0..).zip(cells) {
            let left = Self::GAP + (index % columns) * (cell_width + Self::GAP);
            let top = Self::GAP + (index / columns) * (row_height + Self::GAP);

            Placement {
                left,
                top,
                width: cell_width,
                height: cell_height,
            }
            .draw(image, &mut sheet);
            Label::new(label).draw(&mut sheet, left, top + cell_height);
        }

        sheet
    }

    fn count_columns(count: usize) -> u32 {
        let mut columns = 1;

        while columns * columns < count && columns < Self::COLUMN_LIMIT {
            columns += 1;
        }

        u32::try_from(columns).unwrap_or(1)
    }
}
