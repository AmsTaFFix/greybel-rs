use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use greyhack_script_window::{
    Appearance, CaptureComparison, DisplayItem, DisplayList, Rect, RgbaImage, WindowRaster,
};
use serde::Deserialize;

use crate::support::fixtures::ScriptWindowFixture;

/// Each capture's allowed mismatch count: its current difference plus 2 %, with at least 25 pixels. The differences
/// come from reconstructed sprite edge profiles and glyph edges.
pub const PARITY_BUDGETS: [(&str, usize); 12] = [
    ("empty", 506),
    ("widgets", 2720),
    ("colors", 1510),
    ("states", 960),
    ("focus-input", 658),
    ("focus-button", 827),
    ("focus-checkbox", 763),
    ("wrap", 2170),
    ("progress", 659),
    ("items", 655),
    ("items-dropdown", 646),
    ("textarea", 2190),
];

/// A capture of the game's dialog that `greybel-runtime`'s `game::script_window` test wrote: the PNG of the screen
/// area with the dialog and its glow, and the JSON of its areas.
pub struct GameCapture {
    pub image: RgbaImage,
    pub areas: CaptureAreaTable,
}

#[derive(Deserialize)]
pub struct CaptureAreaTable {
    /// The dialog in the image: x, y, width, height.
    pub dialog: [f32; 4],
    pub widgets: Vec<CaptureWidget>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureWidget {
    pub id: String,
    pub area: [f32; 4],
    pub is_visible: bool,
}

pub struct ParityResult {
    pub comparison: CaptureComparison,
    pub pixel_count: usize,
    pub mismatch_count: usize,
    /// The widgets whose rectangle differs from the game's by more than a pixel, with both rectangles.
    pub widget_mismatches: Vec<String>,
    pub split: DifferenceSplit,
}

/// Locations of mismatch pixels: text or the sprite region beneath them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DifferenceSplit {
    /// Pixels a text changes, with a pixel around them.
    pub glyph: usize,
    /// In a sliced sprite's corner, where both borders meet.
    pub corner: usize,
    /// On the outermost pixel of a sprite's straight edge.
    pub edge: usize,
    /// Within a sliced sprite's border band.
    pub border: usize,
    /// In a sprite's stretched middle, or a simple sprite.
    pub middle: usize,
    /// On a scrollbar's track or handle.
    pub scrollbar: usize,
    /// Under no sprite and no text.
    pub other: usize,
    /// The sprite pixels by sprite name (`fill` for an image without a sprite).
    pub sprites: BTreeMap<String, usize>,
}

impl DifferenceSplit {
    /// A scrollbar is 12 units wide and at least twice as tall.
    const SCROLLBAR_WIDTH: f32 = 12.5;

    /// Classifies each red overlay pixel using display lists with and without text.
    fn measure(list: &DisplayList, overlay: &RgbaImage, appearance: &Appearance) -> Self {
        let full = WindowRaster::draw(list, appearance, 1.0);
        let without_text = WindowRaster::draw(
            &DisplayList {
                items: list
                    .items
                    .iter()
                    .filter(|item| !matches!(item, DisplayItem::Text { .. }))
                    .cloned()
                    .collect(),
                ..list.clone()
            },
            appearance,
            1.0,
        );
        let width = full.width;
        let is_text = |column: u32, row: u32| {
            let index = ((row * width + column) * 4) as usize;

            full.rgba[index..index + 4] != without_text.rgba[index..index + 4]
        };
        let mut split = Self::default();

        for row in 0..overlay.height {
            for column in 0..overlay.width {
                let index = ((row * overlay.width + column) * 4) as usize;

                if overlay.rgba[index..index + 4] != [255, 0, 0, 255] {
                    continue;
                }

                let is_near_text =
                    (row.saturating_sub(1)..=(row + 1).min(overlay.height - 1)).any(|near_row| {
                        (column.saturating_sub(1)..=(column + 1).min(width - 1))
                            .any(|near| is_text(near, near_row))
                    });

                if is_near_text {
                    split.glyph += 1;
                    continue;
                }

                #[expect(clippy::cast_precision_loss, reason = "Capture sizes are small")]
                let point = [
                    column as f32 + 0.5 + list.bounds.x,
                    row as f32 + 0.5 + list.bounds.y,
                ];

                split.add_sprite_pixel(list, point);
            }
        }

        split
    }

    fn add_sprite_pixel(&mut self, list: &DisplayList, point: [f32; 2]) {
        let sprite = list.items.iter().rev().find_map(|item| match item {
            DisplayItem::Sprite {
                rect,
                border,
                is_slice,
                clip,
                sprite,
                ..
            } if rect.contains(point) && clip.is_none_or(|clip| clip.contains(point)) => Some((
                sprite.as_str(),
                *rect,
                if *is_slice { *border } else { [0.0; 4] },
            )),
            DisplayItem::Fill { rect, clip, .. }
                if rect.contains(point) && clip.is_none_or(|clip| clip.contains(point)) =>
            {
                Some(("fill", *rect, [0.0; 4]))
            }
            _ => None,
        });
        let Some((name, rect, [left, bottom, right, top])) = sprite else {
            self.other += 1;

            return;
        };

        *self.sprites.entry(name.to_owned()).or_default() += 1;

        let from_left = point[0] - rect.x;
        let from_right = rect.right() - point[0];
        let from_top = point[1] - rect.y;
        let from_bottom = rect.bottom() - point[1];
        let is_in_side = from_left < left || from_right < right;
        let is_in_end = from_top < top || from_bottom < bottom;

        if rect.width <= Self::SCROLLBAR_WIDTH && rect.height >= 2.0 * rect.width {
            self.scrollbar += 1;
        } else if is_in_side && is_in_end {
            self.corner += 1;
        } else if from_left.min(from_right).min(from_top).min(from_bottom) < 1.0 {
            self.edge += 1;
        } else if is_in_side || is_in_end {
            self.border += 1;
        } else {
            self.middle += 1;
        }
    }
}

impl GameCapture {
    /// `SCRIPT_WINDOW_CAPTURES`, else the game test's output folder.
    pub fn folder() -> PathBuf {
        std::env::var_os("SCRIPT_WINDOW_CAPTURES").map_or_else(
            || {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../target/game-parity/script-window")
            },
            PathBuf::from,
        )
    }

    pub fn overlay_folder() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/game-parity/script-window-core")
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The area starts at integer non-negative pixels inside the capture"
    )]
    pub fn crop(&self, x: f32, y: f32, width: u32, height: u32) -> RgbaImage {
        let (left, top) = (x.round().max(0.0) as u32, y.round().max(0.0) as u32);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);

        for row in top..top + height {
            let start = ((row * self.image.width + left) * 4) as usize;

            rgba.extend_from_slice(&self.image.rgba[start..start + (width * 4) as usize]);
        }

        RgbaImage {
            width,
            height,
            rgba,
        }
    }

    pub fn read(folder: &Path, stem: &str) -> Option<Self> {
        let bytes = std::fs::read(folder.join(format!("{stem}.png"))).ok()?;
        let areas = std::fs::read_to_string(folder.join(format!("{stem}.json"))).ok()?;

        Some(Self {
            image: RgbaImage::decode_png(&bytes).expect("a PNG"),
            areas: serde_json::from_str(&areas).expect("the capture's areas"),
        })
    }
}

impl ParityResult {
    /// The game's areas are rounded to integer pixels.
    const AREA_TOLERANCE: f32 = 1.0;

    pub fn find_budget(stem: &str) -> usize {
        PARITY_BUDGETS
            .iter()
            .find(|(name, _)| *name == stem)
            .map_or(0, |(_, budget)| *budget)
    }

    /// Pixels outside the dialog show the desktop through the glow, and the edited field's caret blinks: both are
    /// omitted.
    pub fn compare(fixture: &ScriptWindowFixture, focus: &str, capture: &GameCapture) -> Self {
        let host = fixture.open(focus);
        let window = host.window().expect("the fixture's window");
        let list = window.display_list();
        let fit = Self::measure(&fixture.stem(focus), &list, window.appearance(), capture);
        let split = DifferenceSplit::measure(&list, &fit.comparison.overlay, window.appearance());
        let [dialog_x, dialog_y, _, _] = capture.areas.dialog;

        let snapshot = window.snapshot();
        let widget_mismatches = capture
            .areas
            .widgets
            .iter()
            .filter(|widget| widget.is_visible)
            .filter_map(|widget| {
                let rect = snapshot
                    .widgets
                    .iter()
                    .find(|ours| ours.id == widget.id)
                    .and_then(|ours| ours.rect)?;
                let ours = [
                    rect.x + dialog_x,
                    rect.y + dialog_y,
                    rect.width,
                    rect.height,
                ];

                // The game's areas are rounded out to integer pixels.
                ours.iter()
                    .zip(&widget.area)
                    .any(|(ours, game)| (ours - game).abs() > Self::AREA_TOLERANCE)
                    .then(|| format!("{} {ours:?} {:?}", widget.id, widget.area))
            })
            .collect();

        Self {
            comparison: fit.comparison,
            pixel_count: fit.pixel_count,
            mismatch_count: fit.mismatch_count,
            widget_mismatches,
            split,
        }
    }

    fn measure(
        stem: &str,
        list: &DisplayList,
        appearance: &Appearance,
        capture: &GameCapture,
    ) -> Fit {
        let mut raster = WindowRaster::draw(list, appearance, 1.0);
        let [x, y, width, height] = capture.areas.dialog;
        // The capture's screen area is rounded out around the dialog, so its margin can be a pixel wider than the
        // glow: the raster's area is cut out of it around the dialog.
        let image = capture.crop(
            x + list.bounds.x,
            y + list.bounds.y,
            raster.width,
            raster.height,
        );
        let dialog = Rect::new(-list.bounds.x, -list.bounds.y, width, height);
        let mut masks = Vec::new();

        if let Some(editor) = &list.editor {
            masks.push(Rect::new(
                editor.clip.x - list.bounds.x - 1.0,
                editor.clip.y - list.bounds.y - 1.0,
                editor.clip.width + 2.0,
                editor.clip.height + 2.0,
            ));
        }

        let mut pixel_count = 0;

        for row in 0..raster.height {
            for column in 0..raster.width {
                #[expect(clippy::cast_precision_loss, reason = "Capture sizes are small")]
                let centre = [column as f32 + 0.5, row as f32 + 0.5];
                let index = ((row * raster.width + column) * 4) as usize;

                if !dialog.contains(centre) || masks.iter().any(|mask| mask.contains(centre)) {
                    raster.rgba[index + 3] = 0;
                } else if raster.rgba[index + 3] == u8::MAX {
                    pixel_count += 1;
                }
            }
        }

        let comparison = CaptureComparison::compare(&raster, &image, CaptureComparison::TOLERANCE)
            .unwrap_or_else(|mismatch| panic!("{stem}: {mismatch}"));
        let mismatch_count = comparison
            .overlay
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| **pixel == [255, 0, 0, 255])
            .count();

        Fit {
            comparison,
            pixel_count,
            mismatch_count,
        }
    }
}

struct Fit {
    comparison: CaptureComparison,
    pixel_count: usize,
    mismatch_count: usize,
}
