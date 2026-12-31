use greyhack_terminal_text::RgbaImage;

pub struct ColorComparison {
    pub reference_mean: [u8; 3],
    pub image_mean: [u8; 3],
    pub histogram_overlap: f64,
    /// Row by row, `columns` tiles per row.
    pub tiles: Vec<TileColorPair>,
    pub columns: u32,
    /// Each tile's reference color in its upper half and the image's color in its lower half.
    pub image: RgbaImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileColorPair {
    pub reference: [u8; 3],
    pub image: [u8; 3],
}

impl TileColorPair {
    /// In percent; negative when darker.
    #[must_use]
    pub fn compute_luma_change(&self) -> f64 {
        let reference = ColorComparison::compute_luma(self.reference);

        if reference < f64::EPSILON {
            return 0.0;
        }

        (ColorComparison::compute_luma(self.image) - reference) / reference * 100.0
    }
}

struct ColorSum {
    channels: [u64; 3],
    count: u64,
}

impl ColorSum {
    const fn new() -> Self {
        Self {
            channels: [0; 3],
            count: 0,
        }
    }

    fn add(&mut self, pixel: [u8; 4]) {
        for (sum, value) in self.channels.iter_mut().zip(pixel) {
            *sum += u64::from(value);
        }

        self.count += 1;
    }

    fn mean(&self) -> [u8; 3] {
        let count = self.count.max(1);

        self.channels
            .map(|sum| u8::try_from(sum / count).unwrap_or(u8::MAX))
    }
}

impl ColorComparison {
    const BIN_LEVELS: usize = 4;
    pub const GRID: u32 = 4;

    /// `reference` must already be resampled to `image`'s size.
    pub(crate) fn new(reference: &RgbaImage, image: &RgbaImage) -> Self {
        let (width, height) = (image.width.max(1), image.height.max(1));
        let tile_count = (Self::GRID * Self::GRID) as usize;
        let mut reference_tiles: Vec<ColorSum> = (0..tile_count).map(|_| ColorSum::new()).collect();
        let mut image_tiles: Vec<ColorSum> = (0..tile_count).map(|_| ColorSum::new()).collect();
        let mut reference_total = ColorSum::new();
        let mut image_total = ColorSum::new();
        let bin_count = Self::BIN_LEVELS.pow(3);
        let mut reference_bins = vec![0u64; bin_count];
        let mut image_bins = vec![0u64; bin_count];
        let pixels = reference
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(image.rgba.as_chunks::<4>().0);

        for (index, (reference_pixel, image_pixel)) in pixels.enumerate() {
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            let column = (index % width) * Self::GRID / width;
            let row = (index / width) * Self::GRID / height;
            let tile = (row.min(Self::GRID - 1) * Self::GRID + column.min(Self::GRID - 1)) as usize;

            reference_tiles[tile].add(*reference_pixel);
            image_tiles[tile].add(*image_pixel);
            reference_total.add(*reference_pixel);
            image_total.add(*image_pixel);
            reference_bins[Self::find_bin(*reference_pixel)] += 1;
            image_bins[Self::find_bin(*image_pixel)] += 1;
        }

        let common_count: u64 = reference_bins
            .iter()
            .zip(&image_bins)
            .map(|(reference, image)| (*reference).min(*image))
            .sum();
        let tiles: Vec<TileColorPair> = reference_tiles
            .iter()
            .zip(&image_tiles)
            .map(|(reference, image)| TileColorPair {
                reference: reference.mean(),
                image: image.mean(),
            })
            .collect();

        #[expect(
            clippy::cast_precision_loss,
            reason = "a share of pixel counts needs no integer precision"
        )]
        let histogram_overlap = common_count as f64 / reference_total.count.max(1) as f64;

        Self {
            reference_mean: reference_total.mean(),
            image_mean: image_total.mean(),
            histogram_overlap,
            image: Self::draw_tiles(&tiles, width, height),
            tiles,
            columns: Self::GRID,
        }
    }

    /// Rec. 601 luma from 0 to 255.
    #[must_use]
    pub fn compute_luma(color: [u8; 3]) -> f64 {
        0.299 * f64::from(color[0]) + 0.587 * f64::from(color[1]) + 0.114 * f64::from(color[2])
    }

    fn find_bin(pixel: [u8; 4]) -> usize {
        let level = |value: u8| usize::from(value) * Self::BIN_LEVELS / 256;

        (level(pixel[0]) * Self::BIN_LEVELS + level(pixel[1])) * Self::BIN_LEVELS + level(pixel[2])
    }

    fn draw_tiles(tiles: &[TileColorPair], width: u32, height: u32) -> RgbaImage {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);

        for y in 0..height {
            let row = (y * Self::GRID / height).min(Self::GRID - 1);
            let tile_top = row * height / Self::GRID;
            let tile_bottom = (row + 1) * height / Self::GRID;
            let is_upper = y < tile_top + (tile_bottom - tile_top) / 2;

            for x in 0..width {
                let column = (x * Self::GRID / width).min(Self::GRID - 1);
                let tile = tiles[(row * Self::GRID + column) as usize];
                let color = if is_upper { tile.reference } else { tile.image };

                rgba.extend_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }

        RgbaImage {
            width,
            height,
            rgba,
        }
    }
}
