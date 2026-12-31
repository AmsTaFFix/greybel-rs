use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use tiny_skia::{IntSize, Pixmap};

use crate::style::SpriteMetrics;

/// A sliced sprite redrawn from its measurements, since no sprite pixels are shipped: each border band takes its
/// edge's colours from the edge inward, the corners are rounded with the radius that fits the measured corner insets
/// and take the edge colours by distance from the rounded edge, and the middle runs from the colour under the top
/// border through the centre to the colour over the bottom border.
pub(crate) struct SpriteImage;

/// The rounded outline of a sliced sprite: where each straight edge's opacity crosses half, and the corner radius.
#[derive(Debug, Clone, Copy)]
struct Outline {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
}

static IMAGES: LazyLock<Mutex<HashMap<String, Option<Pixmap>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

impl SpriteImage {
    const OPAQUE_ALPHA: u8 = 128;
    const RADIUS_STEP: f32 = 0.25;

    /// The sprite's pixels, premultiplied, cached by name; none for a sprite without edge measurements.
    pub(crate) fn find(name: &str, metrics: &SpriteMetrics) -> Option<Pixmap> {
        let mut images = IMAGES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        images
            .entry(name.to_owned())
            .or_insert_with(|| Self::reconstruct(metrics))
            .clone()
    }

    fn reconstruct(metrics: &SpriteMetrics) -> Option<Pixmap> {
        let [width, height] = metrics.size;

        if metrics.edge_top.is_empty() || width == 0 || height == 0 {
            return None;
        }

        let outline = Self::fit_outline(metrics);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);

        for y in 0..height {
            for x in 0..width {
                let color = Self::find_color(metrics, &outline, x, y);
                let alpha = u16::from(color[3]);
                let premultiply = |channel: u8| {
                    u8::try_from((u16::from(channel) * alpha + 127) / 255).unwrap_or(u8::MAX)
                };

                rgba.extend([
                    premultiply(color[0]),
                    premultiply(color[1]),
                    premultiply(color[2]),
                    color[3],
                ]);
            }
        }

        Pixmap::from_vec(rgba, IntSize::from_wh(width, height)?)
    }

    #[expect(clippy::cast_precision_loss, reason = "Sprite sizes are small")]
    fn find_color(metrics: &SpriteMetrics, outline: &Outline, x: u32, y: u32) -> [u8; 4] {
        let [width, height] = metrics.size;
        let [left, bottom, right, top] = metrics.texture_border();
        let (x_center, y_center) = (x as f32 + 0.5, y as f32 + 0.5);
        let from_right = width as f32 - x_center;
        let from_bottom = height as f32 - y_center;
        let is_left = x_center < left;
        let is_right = from_right < right;
        let is_top = y_center < top;
        let is_bottom = from_bottom < bottom;

        if (is_left || is_right) && (is_top || is_bottom) {
            let (horizontal, vertical, side_edge, end_edge) = match (is_left, is_top) {
                (true, true) => (
                    x_center - outline.left,
                    y_center - outline.top,
                    &metrics.edge_left,
                    &metrics.edge_top,
                ),
                (false, true) => (
                    from_right - outline.right,
                    y_center - outline.top,
                    &metrics.edge_right,
                    &metrics.edge_top,
                ),
                (true, false) => (
                    x_center - outline.left,
                    from_bottom - outline.bottom,
                    &metrics.edge_left,
                    &metrics.edge_bottom,
                ),
                (false, false) => (
                    from_right - outline.right,
                    from_bottom - outline.bottom,
                    &metrics.edge_right,
                    &metrics.edge_bottom,
                ),
            };
            let radius = outline.radius;
            let distance = if horizontal < radius && vertical < radius {
                radius - (radius - horizontal).hypot(radius - vertical)
            } else {
                horizontal.min(vertical)
            };
            let (side_margin, end_margin) = if is_left {
                (
                    outline.left,
                    if is_top { outline.top } else { outline.bottom },
                )
            } else {
                (
                    outline.right,
                    if is_top { outline.top } else { outline.bottom },
                )
            };

            let mut color = Self::average(
                Self::sample(side_edge, side_margin + distance),
                Self::sample(end_edge, end_margin + distance),
            );
            // Outside the rounded outline, past where the edge runs start, only the outline's coverage is left.
            let coverage = (side_margin.min(end_margin) + distance + 0.5).clamp(0.0, 1.0);

            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "The coverage is a share from 0 to 1"
            )]
            {
                color[3] = (f32::from(color[3]) * coverage).round() as u8;
            }

            return color;
        }

        if is_top {
            return Self::sample(&metrics.edge_top, y_center);
        }

        if is_bottom {
            return Self::sample(&metrics.edge_bottom, from_bottom);
        }

        if is_left {
            return Self::sample(&metrics.edge_left, x_center);
        }

        if is_right {
            return Self::sample(&metrics.edge_right, from_right);
        }

        let center = metrics.center.unwrap_or([255; 4]);
        let center_top = metrics.center_top.unwrap_or(center);
        let center_bottom = metrics.center_bottom.unwrap_or(center);
        let middle = height as f32 / 2.0;
        let span_top = (middle - top).max(1.0);
        let span_bottom = (height as f32 - bottom - middle).max(1.0);

        if y_center < middle {
            Self::mix(
                center_top,
                center,
                ((y_center - top) / span_top).clamp(0.0, 1.0),
            )
        } else {
            Self::mix(
                center,
                center_bottom,
                ((y_center - middle) / span_bottom).clamp(0.0, 1.0),
            )
        }
    }

    /// The edge's colour at a distance from the sprite's edge, interpolated between its pixels.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "Edge runs are short and the index is clamped to them"
    )]
    fn sample(edge: &[[u8; 4]], distance: f32) -> [u8; 4] {
        let Some(&last) = edge.last() else {
            return [255; 4];
        };
        let position = (distance - 0.5).clamp(0.0, (edge.len() - 1) as f32);
        let index = position.floor() as usize;
        let next = edge.get(index + 1).copied().unwrap_or(last);

        Self::mix(edge[index], next, position - index as f32)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Mixed channels stay within 0–255"
    )]
    fn mix(from: [u8; 4], to: [u8; 4], amount: f32) -> [u8; 4] {
        std::array::from_fn(|channel| {
            let (from, to) = (f32::from(from[channel]), f32::from(to[channel]));

            (from + (to - from) * amount).round().clamp(0.0, 255.0) as u8
        })
    }

    fn average(first: [u8; 4], second: [u8; 4]) -> [u8; 4] {
        Self::mix(first, second, 0.5)
    }

    /// The straight edges where each edge run first reaches half opacity, and the corner radius whose circle best
    /// matches the measured transparent insets of the top left corner's rows.
    #[expect(clippy::cast_precision_loss, reason = "Edge runs and insets are short")]
    fn fit_outline(metrics: &SpriteMetrics) -> Outline {
        let margin = |edge: &[[u8; 4]]| {
            edge.iter()
                .position(|color| color[3] >= Self::OPAQUE_ALPHA)
                .unwrap_or(edge.len()) as f32
        };
        let left = margin(&metrics.edge_left);
        let top = margin(&metrics.edge_top);
        let limit = metrics.texture_border()[0].min(metrics.texture_border()[3]);
        let mut best = (0.0, f32::INFINITY);
        let mut radius = 0.0;

        while radius <= limit {
            let error: f32 = metrics
                .corner_insets
                .iter()
                .enumerate()
                .map(|(row, &inset)| {
                    let vertical = row as f32 + 0.5 - top;

                    if vertical < 0.0 {
                        return 0.0;
                    }

                    let prediction = if vertical < radius {
                        left + radius
                            - (radius * radius - (radius - vertical).powi(2))
                                .max(0.0)
                                .sqrt()
                    } else {
                        left
                    };

                    (prediction.round() - inset as f32).powi(2)
                })
                .sum();

            if error < best.1 {
                best = (radius, error);
            }

            radius += Self::RADIUS_STEP;
        }

        Outline {
            left,
            top,
            right: margin(&metrics.edge_right),
            bottom: margin(&metrics.edge_bottom),
            radius: best.0,
        }
    }
}
