use std::fmt::Write as _;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{
    ImageRegion, ImageTransform, LineSplitRule, OverlapExemption, RgbaImage, TerminalImage,
    TerminalReport,
};
use greyhack_terminal_video::{ColorComparison, ImageComparison, RegionLayout, TileColorPair};
use rmcp::model::ContentBlock;

use super::PngFile;
use crate::server::request::{ComparisonDetail, ImageDetail, ReportDetail, TerminalDetail};

pub struct ImageComparisonRequest {
    pub path: PathBuf,
    pub detail: ComparisonDetail,
    pub region: Option<ImageRegion>,
    pub output_path: Option<PathBuf>,
}

pub struct TerminalInspection {
    pub terminal: TerminalDetail,
    pub report: Option<ReportDetail>,
    pub screenshot: bool,
    pub screenshot_path: Option<PathBuf>,
    pub text_path: Option<PathBuf>,
    pub images: ImageDetail,
    pub image_transform: ImageTransform,
    pub comparison: Option<ImageComparisonRequest>,
    pub overlap_exemption: OverlapExemption,
    pub overlap_glyphs: Vec<char>,
    pub width: f32,
    pub height: f32,
}

impl TerminalInspection {
    pub const DEFAULT_HEIGHT: u16 = 600;
    pub const DEFAULT_WIDTH: u16 = 1000;
    const SIZE_RANGE: (u16, u16) = (100, 4000);

    pub fn compute_window_size(width: Option<u16>, height: Option<u16>) -> (f32, f32) {
        let (width, height) = Self::clamp_window_size(width, height);

        (f32::from(width), f32::from(height))
    }

    pub fn clamp_window_size(width: Option<u16>, height: Option<u16>) -> (u16, u16) {
        let (low, high) = Self::SIZE_RANGE;
        let clamp_size =
            |value: Option<u16>, default: u16| value.unwrap_or(default).clamp(low, high);

        (
            clamp_size(width, Self::DEFAULT_WIDTH),
            clamp_size(height, Self::DEFAULT_HEIGHT),
        )
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "window dimensions are integers from 100 to 4000"
    )]
    pub fn pixel_size(&self) -> (u32, u32) {
        (self.width as u32, self.height as u32)
    }

    pub fn describe_failure_images(&self) -> Option<&'static str> {
        if !self.screenshot {
            return None;
        }

        Some(if self.comparison.is_some() {
            "The screenshot and the comparison image show the terminal when the program failed."
        } else {
            "The screenshot shows the terminal when the program failed."
        })
    }

    pub fn create_contents(
        &self,
        rich_lines: &[String],
        region_layout: &RegionLayout,
        split_rule: LineSplitRule,
        excess_units: usize,
        game_image: Option<&Result<Vec<u8>, String>>,
    ) -> (String, Vec<ContentBlock>) {
        let mut diagnostics: Vec<String> = (excess_units > 0)
            .then(|| {
                format!(
                    "Grey Hack discarded the oldest {excess_units} characters of output printed between two \
                     terminal updates: it sends at most 160000 at once, so print less or wait between prints."
                )
            })
            .into_iter()
            .collect();

        let mut notes: Vec<String> = self
            .text_path
            .as_ref()
            .map(|path| Self::save_text(path, &rich_lines.join("\n")))
            .into_iter()
            .collect();

        if self.report.is_none() && !self.screenshot {
            diagnostics.extend(TerminalReport::tag_diagnostics(rich_lines, split_rule));

            return (Self::format_sections(&diagnostics, &notes), Vec::new());
        }

        let game_size = Self::measure_game_image(game_image);
        let (width, height) = game_size.unwrap_or((self.width, self.height));

        if let Some((width, height)) = game_size
            && self.report.is_some()
        {
            notes.push(format!(
                "Report laid out in Grey Hack's terminal of {width} × {height} px, the size of its screenshot."
            ));
        }

        let report = TerminalReport::new(rich_lines, split_rule, width, height)
            .with_overlap_exemption(self.overlap_exemption.clone())
            .with_overlap_glyphs(self.overlap_glyphs.clone());
        let mut text = String::new();

        if self.report.is_some() {
            text.push_str("\n\nSummary:\n");
            text.push_str(&report.summary());
        }

        if self.report == Some(ReportDetail::Styles) {
            text.push_str("\n\nStyles:\n");
            text.push_str(&report.styles());
        }

        if self.report == Some(ReportDetail::Geometry) {
            text.push_str("\n\nGeometry:\n");
            text.push_str(&report.geometry());
        }

        if self.report == Some(ReportDetail::Lines) {
            text.push_str("\n\nLines:\n");
            text.push_str(&report.line_table());
        }

        diagnostics.extend(report.diagnostics());

        let mut images = Vec::new();

        if self.screenshot {
            let screenshot = match game_image {
                Some(Ok(png)) => {
                    notes.push("Screenshot drawn by Grey Hack.".to_owned());

                    RgbaImage::decode_png(png)
                        .map(|image| self.image_transform.apply(&image))
                        .map_err(|error| {
                            diagnostics.push(format!(
                                "The Grey Hack screenshot couldn't be cropped, scaled or compared: {error}"
                            ));

                            png.clone()
                        })
                }
                Some(Err(reason)) => {
                    notes.push(format!("Screenshot drawn by the simulator: {reason}"));

                    Ok(self.image_transform.apply(&TerminalImage::draw_with_scene(
                        report.view(),
                        1.0,
                        region_layout,
                    )))
                }
                None => Ok(self.image_transform.apply(&TerminalImage::draw_with_scene(
                    report.view(),
                    1.0,
                    region_layout,
                ))),
            };
            let png = match &screenshot {
                Ok(image) => image.encode_png(),
                Err(png) => png.clone(),
            };

            notes.extend(
                self.screenshot_path
                    .as_ref()
                    .map(|path| Self::save_png(path, "screenshot", &png)),
            );

            if self.images == ImageDetail::Inline {
                images.push(ContentBlock::image(STANDARD.encode(png), "image/png"));
            }

            if let (Some(comparison), Ok(screenshot)) = (&self.comparison, &screenshot) {
                let (comparison_notes, image) = Self::compare_images(comparison, screenshot);

                notes.extend(comparison_notes);
                images.extend(image.filter(|_| self.images == ImageDetail::Inline));
            }
        }

        text.push_str(&Self::format_sections(&diagnostics, &notes));

        (text, images)
    }

    /// Grey Hack's screenshot has the size of the game's terminal, which `term.maximize` or the player can change.
    fn measure_game_image(game_image: Option<&Result<Vec<u8>, String>>) -> Option<(f32, f32)> {
        let image = RgbaImage::decode_png(game_image?.as_ref().ok()?).ok()?;

        Some((
            f32::from(u16::try_from(image.width).ok()?),
            f32::from(u16::try_from(image.height).ok()?),
        ))
    }

    pub(crate) fn compare_images(
        comparison: &ImageComparisonRequest,
        screenshot: &RgbaImage,
    ) -> (Vec<String>, Option<ContentBlock>) {
        let path =
            std::path::absolute(&comparison.path).unwrap_or_else(|_| comparison.path.clone());
        let mut notes = Vec::new();
        let (picture_width, picture_height, reference) = match ImageComparison::read_image(&path) {
            Ok(reference) => {
                notes.extend(
                    comparison
                        .region
                        .and_then(|region| Self::describe_region_clip(region, &reference)),
                );

                (
                    reference.width,
                    reference.height,
                    ImageTransform::new(comparison.region, 1.0).apply(&reference),
                )
            }
            Err(error) => {
                return (
                    vec![format!("{} couldn't be compared: {error}", path.display())],
                    None,
                );
            }
        };
        let path = match comparison.region {
            Some(region) => format!(
                "{} ({picture_width}×{picture_height} px) cropped to {}×{} px at ({}, {})",
                path.display(),
                reference.width,
                reference.height,
                region.x,
                region.y
            ),
            None => format!("{} ({picture_width}×{picture_height} px)", path.display()),
        };
        let images = ImageComparison::new(&reference, screenshot);
        let (note, image) = match comparison.detail {
            ComparisonDetail::Side => (
                format!(
                    "Comparison image: {path} on the left, the screenshot on the right, both {} px high. Mean \
                     difference {:.1}% at the screenshot's size.",
                    screenshot.height,
                    images.compose_difference().mean * 100.0
                ),
                images.compose_side_by_side(),
            ),
            ComparisonDetail::Colors => {
                let colors = images.compare_colors();

                (Self::describe_colors(&path, &colors), colors.image)
            }
            ComparisonDetail::Difference => {
                let difference = images.compose_difference();

                (
                    format!(
                        "Difference image: {path} scaled to the screenshot's {}×{} px; brighter pixels differ more \
                         (channel difference × 4). Mean difference {:.1}%.",
                        screenshot.width,
                        screenshot.height,
                        difference.mean * 100.0
                    ),
                    difference.image,
                )
            }
        };

        let png = image.encode_png();

        notes.push(note);

        notes.extend(
            comparison
                .output_path
                .as_ref()
                .map(|path| Self::save_png(path, "comparison image", &png)),
        );

        (
            notes,
            Some(ContentBlock::image(STANDARD.encode(png), "image/png")),
        )
    }

    fn describe_colors(path: &str, colors: &ColorComparison) -> String {
        let format_color = |[red, green, blue]: [u8; 3]| format!("#{red:02X}{green:02X}{blue:02X}");
        let mut text = format!(
            "Color comparison: {path} scaled to the screenshot's size; each of the {}×{} tiles shows the picture's mean \
             color above the screenshot's. Mean color {} in the picture, {} in the screenshot (brightness {:+.0}%); {:.0}% \
             of the pixels share a color bin (4 levels per channel).",
            colors.columns,
            colors.columns,
            format_color(colors.reference_mean),
            format_color(colors.image_mean),
            TileColorPair {
                reference: colors.reference_mean,
                image: colors.image_mean,
            }
            .compute_luma_change(),
            colors.histogram_overlap * 100.0
        );

        for (index, tile) in colors.tiles.iter().enumerate() {
            let columns = colors.columns as usize;
            let _ = write!(
                text,
                "\n  row {} column {}: {} vs {} (brightness {:+.0}%)",
                index / columns + 1,
                index % columns + 1,
                format_color(tile.reference),
                format_color(tile.image),
                tile.compute_luma_change()
            );
        }

        text
    }

    fn describe_region_clip(region: ImageRegion, reference: &RgbaImage) -> Option<String> {
        let right = u64::from(region.x) + u64::from(region.width);
        let bottom = u64::from(region.y) + u64::from(region.height);

        (right > u64::from(reference.width) || bottom > u64::from(reference.height)).then(|| {
            format!(
                "compare_region {}×{} px at ({}, {}) extends past the {}×{} px picture and was clipped to it.",
                region.width, region.height, region.x, region.y, reference.width, reference.height
            )
        })
    }

    pub(crate) fn save_png(path: &std::path::Path, label: &str, png: &[u8]) -> String {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| PngFile::new(path.clone()).write(png));

        match result {
            Ok(()) => format!("Saved the {label} to {}.", path.display()),
            Err(error) => format!(
                "The {label} couldn't be saved to {}: {error}",
                path.display()
            ),
        }
    }

    fn save_text(path: &std::path::Path, text: &str) -> String {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, text));

        match result {
            Ok(()) => format!("Saved the terminal text to {}.", path.display()),
            Err(error) => format!(
                "The terminal text couldn't be saved to {}: {error}",
                path.display()
            ),
        }
    }

    fn format_sections(diagnostics: &[String], notes: &[String]) -> String {
        let mut text = String::new();

        if !diagnostics.is_empty() {
            let _ = write!(text, "\n\nDiagnostics:\n{}", diagnostics.join("\n"));
        }

        if !notes.is_empty() {
            let _ = write!(text, "\n\nNotes:\n{}", notes.join("\n"));
        }

        text
    }
}
