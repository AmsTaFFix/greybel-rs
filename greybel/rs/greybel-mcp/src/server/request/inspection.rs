use greyhack_terminal_text::{ImageRegion, ImageTransform, OverlapExemption};
use schemars::JsonSchema;
use serde::Deserialize;

use super::OptionalText;
use crate::server::program::{ImageComparisonRequest, TerminalInspection};

/// Terminal lines that overlap on purpose: `true` for all of them, or line ranges as numbered in the report.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum OverlapExemptionRequest {
    All(bool),
    Lines(Vec<LineRangeRequest>),
}

impl Default for OverlapExemptionRequest {
    fn default() -> Self {
        Self::All(false)
    }
}

impl From<OverlapExemptionRequest> for OverlapExemption {
    fn from(request: OverlapExemptionRequest) -> Self {
        match request {
            OverlapExemptionRequest::All(false) => Self::None,
            OverlapExemptionRequest::All(true) => Self::All,
            OverlapExemptionRequest::Lines(ranges) => Self::Lines(
                ranges
                    .into_iter()
                    .map(|range| range.first..=range.last.unwrap_or(range.first))
                    .collect(),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub struct LineRangeRequest {
    /// First line, from 1.
    pub first: usize,
    /// Last line; default `first`.
    pub last: Option<usize>,
}

/// How much `report` describes the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ReportDetail {
    /// Line, row and character counts and layout diagnostics.
    Summary,
    /// The summary and each line's styles and layout.
    Styles,
    /// The summary and each printed line's position, height and row count.
    Geometry,
    /// The summary and one row per printed line with its character counts.
    Lines,
}

impl ReportDetail {
    fn deserialize_option<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Self>, D::Error> {
        match serde_json::Value::deserialize(deserializer)? {
            serde_json::Value::Bool(true) => Ok(Some(Self::Summary)),
            serde_json::Value::Bool(false) | serde_json::Value::Null => Ok(None),
            value => Self::deserialize(value)
                .map(Some)
                .map_err(serde::de::Error::custom),
        }
    }
}

/// How screenshot and frame images appear in a result.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImageDetail {
    /// Images inline in the result.
    #[default]
    Inline,
    /// Omits inline images; saved paths are listed.
    #[serde(rename = "saved")]
    Files,
}

/// How `compare_image` is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ComparisonDetail {
    /// The picture beside the screenshot, with the mean difference.
    #[default]
    Side,
    /// Each pixel's difference, amplified four times.
    Difference,
    /// Mean colors over a 4×4 grid, for tuning a palette.
    Colors,
}

/// How much terminal text a result includes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TerminalDetail {
    /// `full`, or `text` when over 8 lines are unreadable.
    #[default]
    Auto,
    /// All terminal text.
    Full,
    /// Only lines with a letter or digit.
    Text,
    /// No terminal text.
    None,
}

impl TerminalDetail {
    const AUTO_GRAPHIC_LINE_LIMIT: usize = 8;
    const COMMAND_CHARACTERS: std::ops::RangeInclusive<char> = '\u{4000}'..='\u{BFFF}';
    /// Shorter runs of those characters are taken for text, such as Chinese.
    const COMMAND_REMNANT_LENGTH: usize = 64;
    const TAG_NAMES: &'static [&'static str] = &[
        "alpha",
        "b",
        "br",
        "color",
        "cspace",
        "font",
        "i",
        "indent",
        "line-height",
        "link",
        "lowercase",
        "mark",
        "mspace",
        "nobr",
        "noparse",
        "page",
        "pos",
        "rotate",
        "s",
        "scale",
        "size",
        "smallcaps",
        "space",
        "sprite",
        "strikethrough",
        "sub",
        "sup",
        "u",
        "uppercase",
        "voffset",
        "width",
    ];

    pub fn select_text(self, screen: &str) -> Option<String> {
        match self {
            Self::Full => Some(screen.to_owned()),
            Self::None => None,
            Self::Text => Some(Self::select_readable_lines(screen, "")),
            Self::Auto => {
                let graphic_line_count =
                    screen.lines().filter(|line| Self::is_graphic(line)).count();

                if graphic_line_count > Self::AUTO_GRAPHIC_LINE_LIMIT {
                    Some(Self::select_readable_lines(
                        screen,
                        "; `terminal: \"full\"` shows them",
                    ))
                } else {
                    Some(screen.to_owned())
                }
            }
        }
    }

    fn is_graphic(line: &str) -> bool {
        if line.trim().is_empty() {
            return false;
        }

        if Self::is_command_remnant(line) {
            return true;
        }

        let (visible, tag_characters) = Self::remove_tag_text(line);

        !visible.chars().any(char::is_alphanumeric) || tag_characters * 2 > line.chars().count()
    }

    fn remove_tag_text(line: &str) -> (String, usize) {
        let mut visible = String::new();
        let mut tag_characters = 0;
        let mut remainder = line;

        if let Some(end) = remainder.find('>')
            && Self::is_tag(&remainder[..end], true)
        {
            tag_characters += end + 1;
            remainder = &remainder[end + 1..];
        }

        while let Some(start) = remainder.find('<') {
            visible.push_str(&remainder[..start]);

            if let Some(end) = remainder[start + 1..].find('>')
                && Self::is_tag(&remainder[start + 1..start + 1 + end], false)
            {
                tag_characters += end + 2;
                remainder = &remainder[start + end + 2..];
                continue;
            }

            if Self::is_tag(&remainder[start + 1..], true) {
                tag_characters += remainder.len() - start;
                remainder = "";
                break;
            }

            visible.push('<');
            remainder = &remainder[start + 1..];
        }

        visible.push_str(remainder);

        (visible, tag_characters)
    }

    fn is_tag(content: &str, is_fragment: bool) -> bool {
        let content = content.trim_end();
        let content = content.strip_prefix('/').unwrap_or(content);

        if let Some(color) = content.strip_prefix('#') {
            return !color.is_empty()
                && color.chars().all(|character| character.is_ascii_hexdigit());
        }

        let name = content.split(['=', ' ', '\t']).next().unwrap_or_default();

        if name.is_empty() {
            return false;
        }

        Self::TAG_NAMES.contains(&name)
            || (is_fragment && Self::TAG_NAMES.iter().any(|tag| tag.starts_with(name)))
    }

    /// A terminal-extension command line whose start Grey Hack cut, so the terminal shows its encoded characters.
    fn is_command_remnant(line: &str) -> bool {
        line.chars().count() >= Self::COMMAND_REMNANT_LENGTH
            && line.chars().all(|character| {
                Self::COMMAND_CHARACTERS.contains(&character) || character == '\u{7}'
            })
    }

    fn select_readable_lines(screen: &str, hint: &str) -> String {
        let remnant_count = screen
            .lines()
            .filter(|line| Self::is_command_remnant(line))
            .count();
        let exclusion_count =
            screen.lines().filter(|line| Self::is_graphic(line)).count() - remnant_count;
        let mut lines: Vec<&str> = screen
            .lines()
            .filter(|line| !line.trim().is_empty() && !Self::is_graphic(line))
            .collect();
        let mut parts = Vec::new();

        if exclusion_count > 0 {
            parts.push(format!("{exclusion_count} lines without letters or digits"));
        }

        if remnant_count > 0 {
            parts.push(format!(
                "{remnant_count} lines of terminal-extension commands Grey Hack cut at an update over 160,000 \
                 characters"
            ));
        }

        let note = format!("({} excluded{hint})", parts.join(" and "));

        if !parts.is_empty() {
            lines.push(&note);
        }

        lines.join("\n")
    }
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TerminalRequest {
    /// Terminal text in the result; default `auto`. Reports, screenshots, frames and performance are unaffected.
    #[serde(default)]
    pub terminal: TerminalDetail,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub struct ImageRegionRequest {
    /// Left edge in window pixels, counted from 0.
    pub x: u32,
    /// Top edge in window pixels, counted from 0.
    pub y: u32,
    /// Width in window pixels, clipped to the image.
    pub width: u32,
    /// Height in window pixels, clipped to the image.
    pub height: u32,
}

impl From<ImageRegionRequest> for ImageRegion {
    fn from(region: ImageRegionRequest) -> Self {
        Self {
            x: region.x,
            y: region.y,
            width: region.width,
            height: region.height,
        }
    }
}

/// What to add about the terminal: a report, a screenshot, or both.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct InspectionRequest {
    #[serde(flatten)]
    pub terminal: TerminalRequest,
    /// Adds a report of the terminal; `true` is `summary`.
    #[serde(default, deserialize_with = "ReportDetail::deserialize_option")]
    pub report: Option<ReportDetail>,
    /// Adds a PNG of the terminal window drawn with Grey Hack's fonts and colors.
    #[serde(default)]
    pub screenshot: bool,
    /// Saves the screenshot as a PNG file at this path, relative to the current folder; implies `screenshot`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub screenshot_path: Option<String>,
    /// Saves the terminal's lines as printed, with rich-text tags and without wrapping, to this text file, relative to
    /// the current folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub text_path: Option<String>,
    /// How screenshot, comparison and frame images appear; default `inline`.
    #[serde(default)]
    pub images: ImageDetail,
    /// Crops screenshots and every saved frame to this rectangle in window pixels before scaling.
    pub region: Option<ImageRegionRequest>,
    /// Zoom for screenshots and saved frames: default 1, from 0.1 to 16; below 1 averages pixels.
    pub scale: Option<f32>,
    /// A PNG or JPEG picture to compare with the screenshot, relative to the current folder; implies `screenshot`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_image: Option<String>,
    /// With `compare_image`: how to present the comparison; default `side`.
    #[serde(default)]
    pub compare: ComparisonDetail,
    /// With `compare_image`: crops the picture to this rectangle in its own pixels before comparing, such as to cut
    /// off borders the screenshot doesn't have.
    pub compare_region: Option<ImageRegionRequest>,
    /// With `compare_image`: saves the comparison image this run creates as a PNG at this path, relative to the current
    /// folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_path: Option<String>,
    /// Omits overlap diagnostics: `true` for every line, or line ranges as the report numbers them, such as
    /// `[{"first": 23, "last": 46}]`.
    #[serde(default)]
    pub ignore_overlaps: OverlapExemptionRequest,
    /// Characters drawn over other glyphs on purpose, such as `["█"]`; overlap diagnostics omit pairs with one of them.
    #[serde(default)]
    pub ignore_overlap_glyphs: Vec<char>,
    /// Terminal window width in pixels: default 1000, from 100 to 4000; reports, screenshots, `term.size` and in-game
    /// layout use it.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels: default 600, from 100 to 4000; the window shows the end of the output.
    pub window_height: Option<u16>,
}

impl InspectionRequest {
    pub fn has_request(&self) -> bool {
        self.report.is_some()
            || self.screenshot
            || self.screenshot_path.is_some()
            || self.compare_image.is_some()
            || self.text_path.is_some()
    }

    pub fn into_inspection(self) -> TerminalInspection {
        let (width, height) =
            TerminalInspection::compute_window_size(self.window_width, self.window_height);

        let region = self.region.map(ImageRegion::from);

        TerminalInspection {
            terminal: self.terminal.terminal,
            report: self.report,
            screenshot: self.screenshot
                || self.screenshot_path.is_some()
                || self.compare_image.is_some(),
            screenshot_path: self.screenshot_path.map(Into::into),
            text_path: self.text_path.map(Into::into),
            images: self.images,
            image_transform: ImageTransform::new(region, self.scale.unwrap_or(1.0)),
            comparison: self.compare_image.map(|path| ImageComparisonRequest {
                path: path.into(),
                detail: self.compare,
                region: self.compare_region.map(ImageRegion::from),
                output_path: self.compare_path.map(Into::into),
            }),
            overlap_exemption: self.ignore_overlaps.into(),
            overlap_glyphs: self.ignore_overlap_glyphs,
            width,
            height,
        }
    }
}
