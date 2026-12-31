use tiny_skia::{Pixmap, PremultipliedColorU8};

use crate::render::WindowRaster;
use crate::style::{TextureQuality, TextureSettings};

/// A sprite texture sampled as the GPU samples it: bilinear taps along the pixel's footprint, up to the anisotropy, in
/// the mip level of the footprint's size divided by the taps (the nearest level, as `FilterMode.Bilinear` takes it).
/// The border bands of a sliced sprite shrink along one axis only, so they take several taps in the top level.
pub(crate) struct TextureFilter<'a> {
    levels: Vec<std::borrow::Cow<'a, Pixmap>>,
    anisotropy: f32,
}

impl<'a> TextureFilter<'a> {
    /// The image's mip chain, box filtered, when its texture has mip levels, and its anisotropy at the game's default
    /// quality level.
    pub(crate) fn new(
        image: &'a Pixmap,
        settings: Option<TextureSettings>,
        quality: &TextureQuality,
    ) -> Self {
        let mut levels = vec![std::borrow::Cow::Borrowed(image)];
        let Some(settings) = settings else {
            return Self {
                levels,
                anisotropy: 1.0,
            };
        };

        while levels.len() < settings.mip_count as usize {
            let Some(next) = Self::reduce(levels.last().expect("a level")) else {
                break;
            };

            levels.push(std::borrow::Cow::Owned(next));
        }

        #[expect(clippy::cast_precision_loss, reason = "Anisotropy is at most 16")]
        let anisotropy = quality.anisotropy(settings.anisotropy) as f32;

        Self { levels, anisotropy }
    }

    /// The premultiplied colour at a point in top-level texels, for a pixel spanning `footprint` texels along each
    /// axis.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "Mip levels and tap counts are small"
    )]
    pub(crate) fn sample(&self, x: f32, y: f32, footprint: [f32; 2]) -> [f32; 4] {
        let [width, height] = footprint.map(|size| size.abs().max(f32::EPSILON));
        let (major, minor) = (width.max(height), width.min(height));

        // Magnified, the GPU takes one bilinear tap in the top level.
        if major <= 1.0 || (self.levels.len() == 1 && self.anisotropy <= 1.0) {
            return WindowRaster::sample(&self.levels[0], x, y);
        }

        let taps = (major / minor).ceil().min(self.anisotropy).max(1.0);
        let lod = (major / taps).log2();
        let level = if lod <= 0.5 {
            0
        } else {
            ((lod + 0.5).ceil() as usize - 1).min(self.levels.len() - 1)
        };
        let image = &self.levels[level];
        let scale = [
            image.width() as f32 / self.levels[0].width() as f32,
            image.height() as f32 / self.levels[0].height() as f32,
        ];
        let is_horizontal = width >= height;
        let count = taps as usize;
        let mut sum = [0.0; 4];

        for tap in 0..count {
            let offset = ((tap as f32 + 0.5) / taps - 0.5) * major;
            let (tap_x, tap_y) = if is_horizontal {
                (x + offset, y)
            } else {
                (x, y + offset)
            };
            let color = WindowRaster::sample(image, tap_x * scale[0], tap_y * scale[1]);

            for (total, channel) in sum.iter_mut().zip(color) {
                *total += channel;
            }
        }

        sum.map(|total| total / taps)
    }

    /// The next mip level: each texel the average of a 2×2 box.
    fn reduce(image: &Pixmap) -> Option<Pixmap> {
        let (width, height) = (image.width(), image.height());

        if width <= 1 && height <= 1 {
            return None;
        }

        let (next_width, next_height) = ((width / 2).max(1), (height / 2).max(1));
        let mut next = Pixmap::new(next_width, next_height)?;

        for row in 0..next_height {
            for column in 0..next_width {
                let mut sum = [0_u32; 4];

                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let pixel = image
                        .pixel(
                            (column * 2 + dx).min(width - 1),
                            (row * 2 + dy).min(height - 1),
                        )
                        .unwrap_or(PremultipliedColorU8::TRANSPARENT);

                    for (total, channel) in sum.iter_mut().zip([
                        pixel.red(),
                        pixel.green(),
                        pixel.blue(),
                        pixel.alpha(),
                    ]) {
                        *total += u32::from(channel);
                    }
                }

                let [red, green, blue, alpha] =
                    sum.map(|total| u8::try_from((total + 2) / 4).unwrap_or(u8::MAX));

                if let Some(color) = PremultipliedColorU8::from_rgba(
                    red.min(alpha),
                    green.min(alpha),
                    blue.min(alpha),
                    alpha,
                ) {
                    next.pixels_mut()[(row * next_width + column) as usize] = color;
                }
            }
        }

        Some(next)
    }
}
