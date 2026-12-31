use crate::{MeshTriangle, MeshVertex, Placement, Point};

/// The triangles of a `Level` scene's walls and planes, split so no edge is longer than an eighth of the fade
/// distance, since light is computed per vertex. The message hook's `LevelGeometry` splits them alike.
pub struct LevelGeometry;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelVertex {
    pub position: [f32; 3],
    pub texel: [f32; 2],
}

impl LevelGeometry {
    pub const SEGMENT_LIMIT: f64 = 20_001.0;

    /// Splits edges at `fade / 8`; returns 1 without fade. Square root, division and ceiling match the message
    /// hook's IEEE 754 operations.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the count is 1 to SEGMENT_LIMIT"
    )]
    #[must_use]
    pub fn count_segments(start: Point, end: Point, fade: f64) -> u64 {
        if fade == 0.0 {
            return 1;
        }

        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let length = (dx * dx + dy * dy).sqrt();

        (length / (fade / 8.0))
            .ceil()
            .clamp(1.0, Self::SEGMENT_LIMIT) as u64
    }

    #[must_use]
    pub fn count_plane_triangles(points: &[Point], fade: f64) -> u64 {
        Self::list_fan(points)
            .map(|[a, b, c]| {
                let split = Self::count_triangle_segments(a, b, c, fade);

                split.saturating_mul(split)
            })
            .fold(0, u64::saturating_add)
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "segment counts stay below the triangle limit, and vertices are drawn in f32"
    )]
    #[must_use]
    pub fn split_wall(
        start: Point,
        end: Point,
        bottom: f64,
        top: f64,
        texel: [f64; 2],
        fade: f64,
    ) -> Vec<[LevelVertex; 3]> {
        let count = Self::count_segments(start, end, fade);
        let [x0, y0] = Self::to_world(start);
        let [x1, y1] = Self::to_world(end);
        let length = ((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0)).sqrt();
        let (bottom, top) = (bottom as f32, top as f32);
        let [u, v] = texel.map(|value| value as f32);
        let corner = |index: u64, z: f32, row: f32| {
            let share = index as f32 / count as f32;

            LevelVertex {
                position: [x0 + (x1 - x0) * share, y0 + (y1 - y0) * share, z],
                texel: [u + length * share, row],
            }
        };
        let mut triangles = Vec::new();

        for index in 0..count {
            let top_left = corner(index, top, v);
            let top_right = corner(index + 1, top, v);
            let bottom_left = corner(index, bottom, v + top - bottom);
            let bottom_right = corner(index + 1, bottom, v + top - bottom);

            triangles.push([top_left, bottom_left, bottom_right]);
            triangles.push([top_left, bottom_right, top_right]);
        }

        triangles
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "split counts stay below the triangle limit, and vertices are drawn in f32"
    )]
    #[must_use]
    pub fn split_plane(
        points: &[Point],
        height: f64,
        texel: [f64; 2],
        fade: f64,
    ) -> Vec<[LevelVertex; 3]> {
        let height = height as f32;
        let offset = texel.map(|value| value as f32);
        let mut triangles = Vec::new();

        for corners in Self::list_fan(points) {
            let [first, second, third] = corners;
            let count = Self::count_triangle_segments(first, second, third, fade);
            let [origin, along, across] = corners.map(Self::to_world);
            let corner = |step_along: u64, step_across: u64| {
                let share_along = step_along as f32 / count as f32;
                let share_across = step_across as f32 / count as f32;
                let position = [0, 1].map(|axis| {
                    origin[axis]
                        + (along[axis] - origin[axis]) * share_along
                        + (across[axis] - origin[axis]) * share_across
                });

                LevelVertex {
                    position: [position[0], position[1], height],
                    texel: [position[0] + offset[0], position[1] + offset[1]],
                }
            };

            for step_along in 0..count {
                for step_across in 0..count - step_along {
                    triangles.push([
                        corner(step_along, step_across),
                        corner(step_along + 1, step_across),
                        corner(step_along, step_across + 1),
                    ]);

                    if step_along + step_across + 1 < count {
                        triangles.push([
                            corner(step_along + 1, step_across),
                            corner(step_along + 1, step_across + 1),
                            corner(step_along, step_across + 1),
                        ]);
                    }
                }
            }
        }

        triangles
    }

    /// Applies scale, roll around x (+z toward +y), pitch around y (+x toward +z), yaw around z (+x toward +y),
    /// then translation.
    #[expect(clippy::cast_possible_truncation, reason = "vertices are drawn in f32")]
    #[must_use]
    pub fn place_mesh(
        vertices: &[MeshVertex],
        placement: &Placement,
        z: f64,
        pitch: f64,
        roll: f64,
    ) -> Vec<LevelVertex> {
        let scale = placement.scale_x as f32;
        let [yaw, pitch, roll] =
            [placement.rotation, pitch, roll].map(|angle| Self::to_radians(angle).sin_cos());
        let origin = [placement.x as f32, placement.y as f32, z as f32];

        vertices
            .iter()
            .map(|vertex| {
                let [x, y, z] = [vertex.x, vertex.y, vertex.z].map(|value| value as f32 * scale);
                let (roll_y, roll_z) = (y * roll.1 + z * roll.0, z * roll.1 - y * roll.0);
                let (pitch_x, pitch_z) = (
                    x * pitch.1 - roll_z * pitch.0,
                    x * pitch.0 + roll_z * pitch.1,
                );
                let (yaw_x, yaw_y) = (
                    pitch_x * yaw.1 - roll_y * yaw.0,
                    pitch_x * yaw.0 + roll_y * yaw.1,
                );

                LevelVertex {
                    position: [yaw_x + origin[0], yaw_y + origin[1], pitch_z + origin[2]],
                    texel: [vertex.u as f32, vertex.v as f32],
                }
            })
            .collect()
    }

    #[must_use]
    pub fn list_mesh_triangles(
        world: &[LevelVertex],
        triangles: &[MeshTriangle],
    ) -> Vec<[LevelVertex; 3]> {
        triangles
            .iter()
            .map(|triangle| [triangle.a, triangle.b, triangle.c].map(|index| world[index as usize]))
            .collect()
    }

    #[expect(clippy::cast_possible_truncation, reason = "vertices are drawn in f32")]
    #[must_use]
    pub fn to_world(point: Point) -> [f32; 2] {
        [point.x as f32, point.y as f32]
    }

    /// Converts to f32 radians before f64 multiplication, matching the message hook.
    #[expect(clippy::cast_possible_truncation, reason = "angles are drawn in f32")]
    #[must_use]
    pub fn to_radians(degrees: f64) -> f32 {
        (degrees * (std::f64::consts::PI / 180.0)) as f32
    }

    fn count_triangle_segments(a: Point, b: Point, c: Point, fade: f64) -> u64 {
        Self::count_segments(a, b, fade)
            .max(Self::count_segments(b, c, fade))
            .max(Self::count_segments(c, a, fade))
    }

    fn list_fan(points: &[Point]) -> impl Iterator<Item = [Point; 3]> + '_ {
        points
            .windows(2)
            .skip(1)
            .map(move |pair| [points[0], pair[0], pair[1]])
    }
}
