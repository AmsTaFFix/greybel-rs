use std::fmt::Write as _;

use greybel_scene_render::SceneRender;
use greybel_terminal_extension::{DockSide, Rgba, SceneFrame};

/// A `greybel:scene` frame as half-block cells, two scene rows per terminal row, fitted to the terminal at the scene's
/// aspect and centred, docked above or below the last printed lines.
pub struct HalfBlockScene<'a> {
    pub frame: &'a SceneFrame,
    pub dock: DockSide,
    /// The printed lines as ANSI text, one per terminal row.
    pub text: &'a str,
    pub columns: u16,
    pub rows: u16,
}

type Color = (u8, u8, u8);

impl HalfBlockScene<'_> {
    /// Grey Hack's region retains at least one printed line.
    const TEXT_ROWS: u16 = 1;
    const UPPER_HALF: char = '▀';

    /// The ANSI that redraws the entire terminal, in one synchronized update.
    pub fn render(&self) -> String {
        let (width, height, colors) = self.sample();
        let scene_rows = u16::try_from(height.div_ceil(2)).unwrap_or(u16::MAX);
        let text_rows = self.rows.saturating_sub(scene_rows);
        let (scene_top, text_top) = match self.dock {
            DockSide::Top => (0, scene_rows),
            DockSide::Bottom => (text_rows, 0),
        };
        let left = (u32::from(self.columns) - width) / 2;
        let mut out = String::from("\x1b[?2026h");

        for row in 0..scene_rows {
            let _ = write!(out, "\x1b[{};1H\x1b[0m\x1b[2K", scene_top + row + 1);

            if left > 0 {
                let _ = write!(out, "\x1b[{}G", left + 1);
            }

            Self::write_cells(&mut out, &colors, width, height, u32::from(row));
        }

        let text = self.text.trim_end_matches(['\r', '\n']);
        let lines: Vec<&str> = if text.is_empty() {
            Vec::new()
        } else {
            text.split('\n')
                .map(|line| line.trim_end_matches('\r'))
                .collect()
        };
        let visible_lines = &lines[lines.len().saturating_sub(usize::from(text_rows))..];
        let visible_rows = u16::try_from(visible_lines.len()).unwrap_or(text_rows);

        for row in visible_rows..text_rows {
            let _ = write!(out, "\x1b[{};1H\x1b[0m\x1b[2K", text_top + row + 1);
        }

        // The last line is written last, so the cursor stays after it.
        for (row, line) in (0..).zip(visible_lines) {
            let _ = write!(
                out,
                "\x1b[{};1H\x1b[0m\x1b[2K{line}\x1b[0m",
                text_top + row + 1
            );
        }

        if visible_lines.is_empty() && text_rows > 0 {
            let _ = write!(out, "\x1b[{};1H", text_top + 1);
        }

        out.push_str("\x1b[?2026l");

        out
    }

    /// Box-filters the frame's pixels to the cells' size; returns the width and height in half cells.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The fitted size is clamped to the terminal"
    )]
    fn sample(&self) -> (u32, u32, Vec<Color>) {
        let frame = self.frame;
        let source_width = frame.area.width.max(1);
        let source_height = frame.area.height.max(1);
        let pixels = SceneRender::pixels(frame);
        let columns = u32::from(self.columns.max(1));
        let half_rows = u32::from(self.rows.saturating_sub(Self::TEXT_ROWS).max(1)) * 2;
        let factor = (f64::from(columns) / f64::from(source_width))
            .min(f64::from(half_rows) / f64::from(source_height));
        let width = ((f64::from(source_width) * factor).round() as u32).clamp(1, columns);
        let height = ((f64::from(source_height) * factor).round() as u32).clamp(1, half_rows);
        let background = frame.background;
        let span = |index: u32, size: u32, source: u32| {
            let start = index * source / size;

            start..((index + 1) * source / size).max(start + 1)
        };
        let mut colors = Vec::with_capacity((width * height) as usize);

        for y in 0..height {
            let rows = span(y, height, source_height);

            for x in 0..width {
                let columns = span(x, width, source_width);
                let mut sum = [0u32; 3];
                let mut count = 0;

                for source_y in rows.clone() {
                    for source_x in columns.clone() {
                        let index = (source_y * source_width + source_x) as usize;
                        let [r, g, b] = Self::blend(pixels.get(index).copied(), background);

                        sum[0] += u32::from(r);
                        sum[1] += u32::from(g);
                        sum[2] += u32::from(b);
                        count += 1;
                    }
                }

                let average = |value: u32| (value / count) as u8;

                colors.push((average(sum[0]), average(sum[1]), average(sum[2])));
            }
        }

        (width, height, colors)
    }

    /// The scene's background is opaque.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "A blend of two bytes fits a byte"
    )]
    fn blend(pixel: Option<Rgba>, background: Rgba) -> [u8; 3] {
        let Some(pixel) = pixel else {
            return [background.r, background.g, background.b];
        };
        let alpha = u32::from(pixel.a);
        let mix = |top: u8, bottom: u8| {
            ((u32::from(top) * alpha + u32::from(bottom) * (255 - alpha)) / 255) as u8
        };

        [
            mix(pixel.r, background.r),
            mix(pixel.g, background.g),
            mix(pixel.b, background.b),
        ]
    }

    fn write_cells(out: &mut String, colors: &[Color], width: u32, height: u32, row: u32) {
        let mut last: Option<(Color, Option<Color>)> = None;

        for x in 0..width {
            let color_at = |y: u32| (y < height).then(|| colors[(y * width + x) as usize]);
            let Some(upper) = color_at(row * 2) else {
                break;
            };
            let lower = color_at(row * 2 + 1);

            if last.is_none_or(|(color, _)| color != upper) {
                let _ = write!(out, "\x1b[38;2;{};{};{}m", upper.0, upper.1, upper.2);
            }

            if last.is_none_or(|(_, color)| color != lower) {
                let _ = match lower {
                    Some((r, g, b)) => write!(out, "\x1b[48;2;{r};{g};{b}m"),
                    None => write!(out, "\x1b[49m"),
                };
            }

            out.push(Self::UPPER_HALF);
            last = Some((upper, lower));
        }

        out.push_str("\x1b[0m");
    }
}
