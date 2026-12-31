use greyhack_terminal_text::RgbaImage;

/// An image as 8-bit Y′CbCr 4:2:0 planes (BT.601, studio range), the layout of YUV4MPEG2's `C420jpeg`.
pub(crate) struct YuvImage {
    pub width: u32,
    pub height: u32,
    pub planes: Vec<u8>,
}

impl YuvImage {
    pub(crate) fn from_rgba(image: &RgbaImage) -> Self {
        let width = image.width.next_multiple_of(2);
        let height = image.height.next_multiple_of(2);
        let pixel = |column: u32, row: u32| -> [i32; 3] {
            let offset = ((row.min(image.height - 1) * image.width + column.min(image.width - 1))
                * 4) as usize;

            [
                i32::from(image.rgba[offset]),
                i32::from(image.rgba[offset + 1]),
                i32::from(image.rgba[offset + 2]),
            ]
        };
        let to_byte = |value: i32| u8::try_from(value.clamp(0, 255)).unwrap_or(u8::MAX);
        let mut planes = Vec::with_capacity((width * height * 3 / 2) as usize);

        for row in 0..height {
            for column in 0..width {
                let [r, g, b] = pixel(column, row);

                planes.push(to_byte(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16));
            }
        }

        let mut blue = Vec::with_capacity((width * height / 4) as usize);
        let mut red = Vec::with_capacity((width * height / 4) as usize);

        for row in (0..height).step_by(2) {
            for column in (0..width).step_by(2) {
                let [mut r, mut g, mut b] = [0; 3];

                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let [pr, pg, pb] = pixel(column + dx, row + dy);

                    r += pr;
                    g += pg;
                    b += pb;
                }

                let (r, g, b) = (r / 4, g / 4, b / 4);

                blue.push(to_byte(((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128));
                red.push(to_byte(((112 * r - 94 * g - 18 * b + 128) >> 8) + 128));
            }
        }

        planes.extend(blue);
        planes.extend(red);

        Self {
            width,
            height,
            planes,
        }
    }
}
