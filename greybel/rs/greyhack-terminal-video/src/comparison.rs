use std::path::Path;

use greyhack_terminal_text::RgbaImage;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::ColorComparison;
use crate::placement::Placement;

pub struct ImageComparison<'a> {
    reference: &'a RgbaImage,
    image: &'a RgbaImage,
}

pub struct ImageDifference {
    pub image: RgbaImage,
    /// Mean absolute difference over all color channels, from 0 to 1.
    pub mean: f64,
}

impl<'a> ImageComparison<'a> {
    const BACKGROUND: [u8; 4] = [16, 20, 24, 255];
    const DIFFERENCE_GAIN: u32 = 4;
    const GAP: u32 = 8;
    const PNG_SIGNATURE: &'static [u8] = b"\x89PNG\r\n\x1a\n";

    pub const fn new(reference: &'a RgbaImage, image: &'a RgbaImage) -> Self {
        Self { reference, image }
    }

    pub fn read_image(path: &Path) -> Result<RgbaImage, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;

        if bytes.starts_with(Self::PNG_SIGNATURE) {
            return RgbaImage::decode_png(&bytes).map_err(|error| error.to_string());
        }

        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(&bytes), options);
        let rgba = decoder
            .decode()
            .map_err(|error| format!("it is neither a PNG nor a readable JPEG file: {error:?}"))?;
        let info = decoder
            .info()
            .ok_or_else(|| "the JPEG file has no image header".to_owned())?;

        Ok(RgbaImage {
            width: u32::from(info.width),
            height: u32::from(info.height),
            rgba,
        })
    }

    #[must_use]
    pub fn compose_side_by_side(&self) -> RgbaImage {
        let height = self.image.height.max(1);
        let reference_width = u32::try_from(
            u64::from(self.reference.width) * u64::from(height)
                / u64::from(self.reference.height.max(1)),
        )
        .unwrap_or(u32::MAX)
        .max(1);
        let width = reference_width + self.image.width + Self::GAP;
        let mut sheet = RgbaImage {
            width,
            height,
            rgba: Self::BACKGROUND.repeat((width * height) as usize),
        };

        Placement {
            left: 0,
            top: 0,
            width: reference_width,
            height,
        }
        .draw(self.reference, &mut sheet);
        Placement {
            left: reference_width + Self::GAP,
            top: 0,
            width: self.image.width,
            height,
        }
        .draw(self.image, &mut sheet);

        sheet
    }

    #[must_use]
    pub fn compose_difference(&self) -> ImageDifference {
        let (width, height) = (self.image.width, self.image.height);
        let reference = self.resample_reference();

        let mut total = 0u64;
        let mut rgba = Vec::with_capacity(reference.rgba.len());

        for (reference_pixel, image_pixel) in reference
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(self.image.rgba.as_chunks::<4>().0)
        {
            for channel in 0..3 {
                let difference = u32::from(reference_pixel[channel].abs_diff(image_pixel[channel]));

                total += u64::from(difference);
                rgba.push(
                    u8::try_from((difference * Self::DIFFERENCE_GAIN).min(255)).unwrap_or(u8::MAX),
                );
            }

            rgba.push(255);
        }

        let channel_count = u64::from(width) * u64::from(height) * 3;

        #[expect(
            clippy::cast_precision_loss,
            reason = "a mean over image channels needs no integer precision"
        )]
        let mean = total as f64 / (channel_count.max(1) * 255) as f64;

        ImageDifference {
            image: RgbaImage {
                width,
                height,
                rgba,
            },
            mean,
        }
    }

    #[must_use]
    pub fn compare_colors(&self) -> ColorComparison {
        ColorComparison::new(&self.resample_reference(), self.image)
    }

    fn resample_reference(&self) -> RgbaImage {
        let (width, height) = (self.image.width, self.image.height);
        let mut reference = RgbaImage {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        };

        Placement {
            left: 0,
            top: 0,
            width,
            height,
        }
        .draw(self.reference, &mut reference);

        reference
    }
}
