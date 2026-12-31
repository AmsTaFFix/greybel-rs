use std::fmt;

use text_mesh_raster::RgbaImage;

/// A raster total with a capture of the game's `ScriptWindow`: the share of pixels whose channels differ by at most
/// the tolerance, and an overlay that shows the raster greyed where it matches and red where it doesn't.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureComparison {
    pub match_share: f64,
    pub overlay: RgbaImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeMismatch {
    pub raster: (u32, u32),
    pub capture: (u32, u32),
}

impl CaptureComparison {
    /// The terminal parity tests' channel tolerance.
    pub const TOLERANCE: u8 = 8;

    /// Compares the colour channels of every pixel that is opaque in the raster: the capture shows the desktop where the
    /// raster's rounded corners are transparent.
    pub fn compare(
        raster: &RgbaImage,
        capture: &RgbaImage,
        tolerance: u8,
    ) -> Result<Self, SizeMismatch> {
        if (raster.width, raster.height) != (capture.width, capture.height) {
            return Err(SizeMismatch {
                raster: (raster.width, raster.height),
                capture: (capture.width, capture.height),
            });
        }

        let mut overlay = Vec::with_capacity(raster.rgba.len());
        let mut total = 0_u32;
        let mut matches = 0_u32;

        for (actual, reference) in raster
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(capture.rgba.as_chunks::<4>().0)
        {
            if actual[3] != u8::MAX {
                overlay.extend([0, 0, 0, 0]);
                continue;
            }

            total += 1;

            if (0..3).all(|channel| actual[channel].abs_diff(reference[channel]) <= tolerance) {
                matches += 1;

                let grey = u8::try_from(
                    (u32::from(actual[0]) + u32::from(actual[1]) + u32::from(actual[2])) / 6,
                )
                .unwrap_or(u8::MAX);

                overlay.extend([grey, grey, grey, u8::MAX]);
            } else {
                overlay.extend([255, 0, 0, u8::MAX]);
            }
        }

        Ok(Self {
            match_share: if total == 0 {
                1.0
            } else {
                f64::from(matches) / f64::from(total)
            },
            overlay: RgbaImage {
                width: raster.width,
                height: raster.height,
                rgba: overlay,
            },
        })
    }
}

impl fmt::Display for SizeMismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the raster is {}×{} but the capture {}×{}",
            self.raster.0, self.raster.1, self.capture.0, self.capture.1
        )
    }
}

impl std::error::Error for SizeMismatch {}
