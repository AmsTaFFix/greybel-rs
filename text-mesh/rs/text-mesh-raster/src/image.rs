#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageTransform {
    pub region: Option<ImageRegion>,
    /// Zoom factor: above 1 repeats pixels (nearest neighbour), below 1 averages the pixels each output pixel covers.
    pub scale: f32,
}

impl Default for ImageTransform {
    fn default() -> Self {
        Self {
            region: None,
            scale: 1.0,
        }
    }
}

impl ImageTransform {
    pub const MAX_SCALE: f32 = 16.0;
    pub const MIN_SCALE: f32 = 0.1;

    #[must_use]
    pub fn new(region: Option<ImageRegion>, scale: f32) -> Self {
        Self {
            region,
            scale: if scale.is_finite() {
                scale.clamp(Self::MIN_SCALE, Self::MAX_SCALE)
            } else {
                1.0
            },
        }
    }

    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "image dimensions and the clamped scale keep every value within u32 and f32 precision"
    )]
    pub fn apply(self, image: &RgbaImage) -> RgbaImage {
        let region = self.resolve_region(image);
        let width = ((region.width as f32 * self.scale).round() as u32).max(1);
        let height = ((region.height as f32 * self.scale).round() as u32).max(1);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        let source_span = |output: u32, size: u32| {
            let start = ((output as f32 / self.scale) as u32).min(size - 1);
            let end = (((output + 1) as f32 / self.scale).ceil() as u32).clamp(start + 1, size);

            (start, if self.scale >= 1.0 { start + 1 } else { end })
        };

        for y in 0..height {
            let (top, bottom) = source_span(y, region.height);

            for x in 0..width {
                let (left, right) = source_span(x, region.width);
                let mut sum = [0u32; 4];

                for source_y in top..bottom {
                    for source_x in left..right {
                        let source = (((region.y + source_y) * image.width + region.x + source_x)
                            * 4) as usize;

                        for (total, value) in sum.iter_mut().zip(&image.rgba[source..source + 4]) {
                            *total += u32::from(*value);
                        }
                    }
                }

                let count = (bottom - top) * (right - left);

                rgba.extend(sum.iter().map(|total| ((total + count / 2) / count) as u8));
            }
        }

        RgbaImage {
            width,
            height,
            rgba,
        }
    }

    fn resolve_region(self, image: &RgbaImage) -> ImageRegion {
        let Some(region) = self.region else {
            return ImageRegion {
                x: 0,
                y: 0,
                width: image.width,
                height: image.height,
            };
        };
        let x = region.x.min(image.width.saturating_sub(1));
        let y = region.y.min(image.height.saturating_sub(1));

        ImageRegion {
            x,
            y,
            width: region.width.max(1).min(image.width - x),
            height: region.height.max(1).min(image.height - y),
        }
    }
}

impl RgbaImage {
    pub fn decode_png(png: &[u8]) -> Result<Self, png::DecodingError> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(png));

        decoder.set_transformations(png::Transformations::normalize_to_color8());

        let mut reader = decoder.read_info()?;
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .expect("the decoded PNG has a buffer size")
        ];
        let info = reader.next_frame(&mut buffer)?;
        let data = &buffer[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => data.to_vec(),
            png::ColorType::Rgb => data
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], u8::MAX])
                .collect(),
            png::ColorType::Grayscale => data
                .iter()
                .flat_map(|&value| [value, value, value, u8::MAX])
                .collect(),
            png::ColorType::GrayscaleAlpha => data
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
                .collect(),
            png::ColorType::Indexed => {
                unreachable!("the PNG decoder expands indexed pixels")
            }
        };

        Ok(Self {
            width: info.width,
            height: info.height,
            rgba,
        })
    }

    #[must_use]
    pub fn encode_png(&self) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.width, self.height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);

        let mut writer = encoder
            .write_header()
            .expect("a PNG header writes to memory");

        writer
            .write_image_data(&self.rgba)
            .expect("the RGBA rows match the image size");
        writer.finish().expect("a PNG writes to memory");

        file
    }
}
