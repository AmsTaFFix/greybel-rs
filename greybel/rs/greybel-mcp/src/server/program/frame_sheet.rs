use std::fmt::Write as _;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::{ImageTransform, LineSplitRule, RgbaImage};
use greyhack_terminal_video::{
    ContactSheet, Frame, FrameChange, FrameLog, FrameRenderer, FrameSelection, FrameWindow,
};
use rmcp::model::ContentBlock;

use super::window::WindowComposite;
use super::{PngFile, VisibleFrame, WindowReport};
use crate::server::request::ImageDetail;

pub struct FrameChoice {
    total_count: usize,
    window: FrameWindow,
    frames: Vec<(String, Frame)>,
    notes: Vec<String>,
    has_game_images: bool,
    has_absent_images: bool,
}

impl FrameChoice {
    pub const fn has_game_images(&self) -> bool {
        self.has_game_images
    }
}

pub struct FrameScreenshot {
    frame: VisibleFrame,
    image: RgbaImage,
}

impl FrameScreenshot {
    pub fn new(frame: Option<VisibleFrame>, png: Option<&Result<Vec<u8>, String>>) -> Option<Self> {
        Some(Self {
            frame: frame?,
            image: RgbaImage::decode_png(png?.as_ref().ok()?).ok()?,
        })
    }

    // The runtime reuses an earlier frame's image when its capture fails.
    fn is_distinct(&self, log: &FrameLog) -> bool {
        let Some(earlier) = log
            .frames()
            .iter()
            .rev()
            .find_map(|frame| frame.image.as_ref())
        else {
            return false;
        };

        earlier.width == self.image.width
            && earlier.height == self.image.height
            && earlier.rgba != self.image.rgba
    }
}

pub struct FrameSheetConfig {
    pub selection: FrameSelection,
    pub window: FrameWindow,
    pub is_separate: bool,
    pub is_change_report: bool,
    pub has_windows: bool,
    pub folder: Option<PathBuf>,
    pub sheet_path: Option<PathBuf>,
}

pub struct FrameSheet {
    config: FrameSheetConfig,
    renderer: FrameRenderer,
    image_transform: ImageTransform,
}

impl FrameSheet {
    pub fn new(
        config: FrameSheetConfig,
        split_rule: LineSplitRule,
        width: f32,
        height: f32,
        image_transform: ImageTransform,
    ) -> Self {
        Self {
            config,
            renderer: FrameRenderer::new(split_rule, width, height),
            image_transform,
        }
    }

    pub fn select_from(
        &self,
        log: &FrameLog,
        first: usize,
        screenshot: Option<FrameScreenshot>,
    ) -> FrameChoice {
        let screenshot = screenshot.filter(|screenshot| screenshot.is_distinct(log));
        let mut choice = self.select(&log.list_from(first), log, first, screenshot.as_ref());

        if !matches!(self.config.selection, FrameSelection::Times(_))
            && let Some(start) = log.find_retention_start(first)
            && self.config.window.from.is_none_or(|from| from < start)
        {
            choice.notes.push(format!(
                "Times before {:.2} s are unavailable: only the last {} frames are retained.",
                start.as_secs_f64(),
                FrameLog::FRAME_LIMIT
            ));
        }

        choice
    }

    fn select(
        &self,
        frames: &[(usize, &Frame)],
        log: &FrameLog,
        first: usize,
        screenshot: Option<&FrameScreenshot>,
    ) -> FrameChoice {
        let frames = self.config.window.filter(frames);
        let has_images = log.has_images();
        let mut notes = self
            .config
            .selection
            .describe_time_matches(&frames, log, first);
        let mut cells = Vec::new();
        let mut absent = Vec::new();

        for (number, frame) in self.config.selection.select(&frames, has_images) {
            let blank = if self.renderer.is_blank(frame) {
                " (empty)"
            } else {
                ""
            };
            let seconds = frame.time.as_secs_f64();
            let label = format!("#{number} {seconds:.2}s{blank}");

            if !has_images || frame.image.is_some() {
                cells.push((label, frame.clone()));

                continue;
            }

            match screenshot {
                Some(screenshot) if screenshot.frame.number == number => {
                    notes.push(format!(
                        "Frame #{number} at {seconds:.2} s has no image of its own; its cell is Grey Hack's \
                         screenshot at {:.2} s, while the frame was still on screen.",
                        screenshot.frame.time.as_secs_f64()
                    ));
                    cells.push((
                        format!("{label} (screenshot)"),
                        Frame {
                            image: Some(screenshot.image.clone()),
                            ..frame.clone()
                        },
                    ));
                }
                _ => absent.push(format!("#{number} at {seconds:.2} s")),
            }
        }

        match absent.as_slice() {
            [] => {}
            [frame] => notes.push(format!(
                "Frame {frame} has no image: Grey Hack captured no screenshot of it."
            )),
            frames => notes.push(format!(
                "Frames {} have no image: Grey Hack captured no screenshot of them.",
                frames.join(", ")
            )),
        }

        FrameChoice {
            total_count: frames.len(),
            window: self.config.window,
            frames: cells,
            notes,
            has_game_images: has_images,
            has_absent_images: !absent.is_empty(),
        }
    }

    fn describe_no_frames(choice: &FrameChoice) -> String {
        let mut text = if choice.has_absent_images {
            "\n\nFrames: none with an image from Grey Hack; times in seconds since the program started.".to_owned()
        } else if choice.total_count > 0 {
            "\n\nFrames: none at the requested times, in seconds since the program started."
                .to_owned()
        } else if choice.window.is_open() {
            "\n\nFrames: none; no output arrived.".to_owned()
        } else {
            format!(
                "\n\nFrames: none{}, in seconds since the program started.",
                choice.window.format()
            )
        };

        for note in &choice.notes {
            let _ = write!(text, "\n{note}");
        }

        text
    }

    pub async fn create_contents(
        &self,
        choice: FrameChoice,
        image_detail: ImageDetail,
        windows: Option<&WindowReport>,
    ) -> (String, Vec<ContentBlock>) {
        if choice.frames.is_empty() {
            return (Self::describe_no_frames(&choice), Vec::new());
        }

        let mut text = self.format_heading(&choice, image_detail);
        let cells = choice.frames;
        let (window_images, composite) = self.draw_windows(&cells, windows, &mut text);
        let renderer = self.renderer;
        let image_transform = self.image_transform;
        let is_separate = self.config.is_separate;
        let is_change_report = self.config.is_change_report;
        let folder = self.config.folder.clone();
        let sheet_path = self.config.sheet_path.clone();
        let (file_notes, images) = tokio::task::spawn_blocking(move || {
            let mut notes = Vec::new();
            let frame_images: Vec<(String, _, Frame)> = cells
                .into_iter()
                .enumerate()
                .map(|(index, (label, frame))| {
                    let image = image_transform.apply(&renderer.render_frame(&frame));
                    let window = window_images.get(index).and_then(Option::as_ref);

                    (
                        label,
                        WindowComposite::place(composite.as_ref(), image, window),
                        frame,
                    )
                })
                .collect();

            if is_change_report {
                notes.extend(Self::describe_changes(&frame_images));
            }

            let cells: Vec<(String, _)> = frame_images
                .into_iter()
                .map(|(label, image, _)| (label, image))
                .collect();

            notes.extend(
                folder
                    .as_deref()
                    .map(|folder| Self::save_frames(folder, &cells))
                    .unwrap_or_default(),
            );

            let sheet = (sheet_path.is_some() || !is_separate)
                .then(|| ContactSheet::new(&cells).compose().encode_png());

            if let (Some(path), Some(sheet)) = (&sheet_path, &sheet) {
                notes.push(Self::save_sheet(path, sheet));
            }

            let images = if image_detail == ImageDetail::Files {
                Vec::new()
            } else if is_separate {
                cells
                    .into_iter()
                    .map(|(_, image)| image.encode_png())
                    .collect()
            } else {
                sheet.into_iter().collect()
            };

            (notes, images)
        })
        .await
        .unwrap_or_default();

        for note in file_notes {
            let _ = write!(text, "\n{note}");
        }

        (
            text,
            images
                .into_iter()
                .map(|png| ContentBlock::image(STANDARD.encode(png), "image/png"))
                .collect(),
        )
    }

    fn format_heading(&self, choice: &FrameChoice, image_detail: ImageDetail) -> String {
        let source = if choice.has_game_images {
            " drawn by Grey Hack"
        } else {
            ""
        };
        let mut text = format!(
            "\n\nFrames{source}: {} of {}{}{}, in seconds since the program started:",
            choice.frames.len(),
            choice.total_count,
            choice.window.format(),
            self.describe_destination(image_detail)
        );

        for (label, _) in &choice.frames {
            let _ = write!(text, " {label}");
        }

        for note in &choice.notes {
            let _ = write!(text, "\n{note}");
        }

        if choice
            .frames
            .iter()
            .any(|(label, _)| label.ends_with(" (empty)"))
        {
            text.push_str(
                "\nFrames marked empty show no text and no scene: the program had printed nothing visible yet or had \
                 cleared the terminal.",
            );
        }

        text
    }

    fn draw_windows(
        &self,
        cells: &[(String, Frame)],
        windows: Option<&WindowReport>,
        text: &mut String,
    ) -> (Vec<Option<RgbaImage>>, Option<WindowComposite>) {
        if !self.config.has_windows {
            return (Vec::new(), None);
        }

        let images: Vec<Option<RgbaImage>> = windows
            .map(|report| {
                cells
                    .iter()
                    .map(|(_, frame)| {
                        report
                            .find_window_at(frame.time)
                            .map(|window| window.draw(1.0))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let composite = WindowComposite::new(images.iter().flatten());

        text.push_str(if composite.is_some() {
            "\nEach frame shows the script window to its right, drawn by Greybel's window core."
        } else {
            "\nNo selected frame had a script window on screen."
        });

        (images, composite)
    }

    fn describe_destination(&self, image_detail: ImageDetail) -> &'static str {
        let is_file = self.config.folder.is_some() || self.config.sheet_path.is_some();

        match image_detail {
            ImageDetail::Files if is_file => ", saved as PNG files",
            ImageDetail::Files => ", without images",
            ImageDetail::Inline if self.config.is_separate => ", one image each",
            ImageDetail::Inline => ", in one contact sheet, row by row",
        }
    }

    fn describe_changes(
        frames: &[(String, greyhack_terminal_text::RgbaImage, Frame)],
    ) -> Vec<String> {
        frames
            .windows(2)
            .map(|pair| {
                let [
                    (previous_label, previous_image, previous),
                    (label, image, frame),
                ] = pair
                else {
                    unreachable!("windows of two")
                };
                let Some(change) = FrameChange::measure(previous_image, image) else {
                    return format!("{previous_label} → {label}: the images differ in size.");
                };
                let rows = change.rows.map_or_else(String::new, |(first, last)| {
                    format!(", pixel rows {first}–{last}")
                });

                format!(
                    "{previous_label} → {label}: {} pixels changed ({:.2}%){rows}{}",
                    change.pixel_count,
                    change.share() * 100.0,
                    if change.is_flicker(previous, frame) {
                        "; same printed text and scene frame, so Grey Hack drew it differently: flicker"
                    } else {
                        ""
                    }
                )
            })
            .collect()
    }

    fn save_sheet(path: &std::path::Path, png: &[u8]) -> String {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| PngFile::new(path.clone()).write(png));

        match result {
            Ok(()) => format!("Saved the contact sheet to {}.", path.display()),
            Err(error) => format!(
                "The contact sheet couldn't be saved to {}: {error}",
                path.display()
            ),
        }
    }

    fn save_frames(
        folder: &std::path::Path,
        cells: &[(String, greyhack_terminal_text::RgbaImage)],
    ) -> Vec<String> {
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_owned());

        if let Err(error) = std::fs::create_dir_all(&folder) {
            return vec![format!(
                "Frames couldn't be saved to {}: {error}",
                folder.display()
            )];
        }

        cells
            .iter()
            .map(|(label, image)| {
                let name = label.strip_prefix('#').unwrap_or(label).replace(' ', "-");
                let path = folder.join(format!("frame-{name}.png"));

                match PngFile::new(path.clone()).write(&image.encode_png()) {
                    Ok(()) => format!("Saved frame {label} to {}.", path.display()),
                    Err(error) => format!(
                        "Frame {label} couldn't be saved to {}: {error}",
                        path.display()
                    ),
                }
            })
            .collect()
    }
}
