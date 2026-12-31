use std::sync::Arc;

use crate::{
    Area, Command, LevelGeometry, MeshTriangle, MeshVertex, Placement, Point, Rgba, ShapeArea,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    pub content: ObjectContent,
    pub placement: Placement,
    pub order: i32,
    pub tint: Rgba,
    pub light: u8,
    pub is_visible: bool,
    pub is_screen: bool,
    /// The factors of the camera's movement that move a camera-layer object.
    pub scroll: Point,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ObjectContent {
    Sprite {
        image: u32,
        source: Area,
        pivot: Point,
        has_pivot: bool,
    },
    Shape {
        points: Vec<Point>,
        fill: Rgba,
        outline: Rgba,
        outline_width: f64,
    },
    Segment {
        start: Point,
        end: Point,
        color: Rgba,
        width: f64,
    },
    Text {
        text: String,
        size: u32,
        color: Rgba,
        is_sharp: bool,
    },
    Tilemap {
        image: u32,
        tile_width: u32,
        tile_height: u32,
        columns: u32,
        rows: u32,
        tiles: Vec<u16>,
    },
    Wall {
        image: u32,
        start: Point,
        end: Point,
        bottom: f64,
        top: f64,
        u: f64,
        v: f64,
    },
    Plane {
        image: u32,
        points: Vec<Point>,
        z: f64,
        u: f64,
        v: f64,
    },
    Billboard {
        image: u32,
        source: Area,
        pivot: Point,
        has_pivot: bool,
        z: f64,
    },
    Mesh {
        image: u32,
        vertices: Arc<[MeshVertex]>,
        triangles: Arc<[MeshTriangle]>,
        z: f64,
        pitch: f64,
        roll: f64,
    },
    Background {
        image: u32,
        turn_width: u32,
        top: f64,
    },
}

impl SceneObject {
    pub const DEFAULT_SCROLL: Point = Point { x: 1.0, y: 1.0 };
    pub const TRIANGLE_MEMORY: usize = 12;
    pub const VERTEX_MEMORY: usize = 20;

    pub(crate) const fn new(content: ObjectContent, placement: Placement, order: i32) -> Self {
        Self {
            content,
            placement,
            order,
            tint: Rgba::from_rgba(u32::MAX),
            light: u8::MAX,
            is_visible: true,
            is_screen: false,
            scroll: Self::DEFAULT_SCROLL,
        }
    }

    /// Triangles of its shape: a polygon of n points n - 2, a segment 2, an outline 2 per side; a wall's segments and
    /// a plane's split fan with the fade distance `fade` (world units, 0 without a fade), a mesh its triangles, a
    /// billboard and a background 2.
    #[must_use]
    pub fn triangle_count(&self, fade: f64) -> u64 {
        match &self.content {
            ObjectContent::Shape {
                points,
                outline_width,
                ..
            } => {
                let count = points.len() as u64;

                count - 2 + if *outline_width > 0.0 { count * 2 } else { 0 }
            }
            ObjectContent::Wall { start, end, .. } => {
                LevelGeometry::count_segments(*start, *end, fade).saturating_mul(2)
            }
            ObjectContent::Plane { points, .. } => {
                LevelGeometry::count_plane_triangles(points, fade)
            }
            ObjectContent::Mesh { triangles, .. } => triangles.len() as u64,
            ObjectContent::Segment { .. }
            | ObjectContent::Billboard { .. }
            | ObjectContent::Background { .. } => 2,
            _ => 0,
        }
    }

    #[must_use]
    pub fn memory(&self) -> usize {
        match &self.content {
            ObjectContent::Tilemap { tiles, .. } => size_of_val(tiles.as_slice()),
            ObjectContent::Mesh {
                vertices,
                triangles,
                ..
            } => vertices.len() * Self::VERTEX_MEMORY + triangles.len() * Self::TRIANGLE_MEMORY,
            _ => 0,
        }
    }

    pub(crate) fn to_commands(&self, id: u32) -> Vec<Command> {
        let mut commands = vec![self.create_command(id)];

        if self.tint != Rgba::from_rgba(u32::MAX) {
            commands.push(Command::Tint {
                object: id,
                color: self.tint.to_rgba(),
            });
        }

        if !self.is_visible {
            commands.push(Command::Visibility {
                object: id,
                is_visible: false,
            });
        }

        if self.is_screen {
            commands.push(Command::Layer {
                object: id,
                is_screen: true,
            });
        }

        if self.scroll != Self::DEFAULT_SCROLL {
            commands.push(Command::Scroll {
                object: id,
                x: self.scroll.x,
                y: self.scroll.y,
            });
        }

        commands
    }

    #[expect(
        clippy::too_many_lines,
        reason = "each object kind maps to its command fields"
    )]
    fn create_command(&self, object: u32) -> Command {
        let (placement, order, light) = (self.placement, self.order, self.light);

        match &self.content {
            ObjectContent::Sprite {
                image,
                source,
                pivot,
                has_pivot,
            } => Command::Sprite {
                object,
                image: *image,
                source: *source,
                has_pivot: *has_pivot,
                pivot: *pivot,
                placement,
                order,
            },
            ObjectContent::Shape {
                points,
                fill,
                outline,
                outline_width,
            } => ObjectContent::create_shape_command(
                object,
                points,
                [*fill, *outline],
                *outline_width,
                placement,
                order,
            ),
            ObjectContent::Segment {
                start,
                end,
                color,
                width,
            } => Command::Segment {
                object,
                x0: start.x,
                y0: start.y,
                x1: end.x,
                y1: end.y,
                color: color.to_rgba(),
                width: *width,
                placement,
                order,
            },
            ObjectContent::Text {
                text,
                size,
                color,
                is_sharp,
            } => Command::Text {
                object,
                text: text.clone(),
                size: *size,
                color: color.to_rgba(),
                is_sharp: *is_sharp,
                placement,
                order,
            },
            ObjectContent::Tilemap {
                image,
                tile_width,
                tile_height,
                columns,
                rows,
                tiles,
            } => Command::Tilemap {
                object,
                image: *image,
                tile_width: *tile_width,
                tile_height: *tile_height,
                columns: *columns,
                rows: *rows,
                tiles: tiles.clone(),
                placement,
                order,
            },
            ObjectContent::Wall {
                image,
                start,
                end,
                bottom,
                top,
                u,
                v,
            } => Command::Wall {
                object,
                image: *image,
                x0: start.x,
                y0: start.y,
                x1: end.x,
                y1: end.y,
                bottom: *bottom,
                top: *top,
                u: *u,
                v: *v,
                light,
            },
            ObjectContent::Plane {
                image,
                points,
                z,
                u,
                v,
            } => Command::Plane {
                object,
                image: *image,
                points: points.clone(),
                z: *z,
                u: *u,
                v: *v,
                light,
            },
            ObjectContent::Billboard {
                image,
                source,
                pivot,
                has_pivot,
                z,
            } => Command::Billboard {
                object,
                image: *image,
                source: *source,
                has_pivot: *has_pivot,
                pivot: *pivot,
                x: placement.x,
                y: placement.y,
                z: *z,
                scale_x: placement.scale_x,
                scale_y: placement.scale_y,
                light,
            },
            ObjectContent::Mesh {
                image,
                vertices,
                triangles,
                z,
                pitch,
                roll,
            } => Command::Mesh {
                object,
                image: *image,
                vertices: vertices.to_vec(),
                triangles: triangles.to_vec(),
                x: placement.x,
                y: placement.y,
                z: *z,
                yaw: placement.rotation,
                pitch: *pitch,
                roll: *roll,
                scale: placement.scale_x,
                light,
            },
            ObjectContent::Background {
                image,
                turn_width,
                top,
            } => Command::Background {
                object,
                image: *image,
                turn_width: *turn_width,
                top: *top,
            },
        }
    }

    #[must_use]
    pub const fn image(&self) -> Option<u32> {
        match &self.content {
            ObjectContent::Sprite { image, .. }
            | ObjectContent::Tilemap { image, .. }
            | ObjectContent::Wall { image, .. }
            | ObjectContent::Plane { image, .. }
            | ObjectContent::Billboard { image, .. }
            | ObjectContent::Mesh { image, .. }
            | ObjectContent::Background { image, .. } => Some(*image),
            _ => None,
        }
    }
}

impl ObjectContent {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Sprite { .. } => "sprite",
            Self::Shape { .. } => "shape",
            Self::Segment { .. } => "segment",
            Self::Text { .. } => "text",
            Self::Tilemap { .. } => "tile map",
            Self::Wall { .. } => "wall",
            Self::Plane { .. } => "plane",
            Self::Billboard { .. } => "billboard",
            Self::Mesh { .. } => "mesh",
            Self::Background { .. } => "background",
        }
    }

    #[must_use]
    pub const fn is_flat(&self) -> bool {
        matches!(
            self,
            Self::Sprite { .. }
                | Self::Shape { .. }
                | Self::Segment { .. }
                | Self::Text { .. }
                | Self::Tilemap { .. }
        )
    }

    #[must_use]
    pub fn pivot(&self, image_pivot: Option<Point>) -> Point {
        match self {
            Self::Sprite {
                source,
                pivot,
                has_pivot,
                ..
            }
            | Self::Billboard {
                source,
                pivot,
                has_pivot,
                ..
            } => match image_pivot {
                Some(image_pivot) if !has_pivot => Point {
                    x: image_pivot.x - f64::from(source.x),
                    y: image_pivot.y - f64::from(source.y),
                },
                _ => *pivot,
            },
            _ => Point { x: 0.0, y: 0.0 },
        }
    }

    fn create_shape_command(
        object: u32,
        points: &[Point],
        [fill, outline]: [Rgba; 2],
        outline_width: f64,
        placement: Placement,
        order: i32,
    ) -> Command {
        let (fill, outline) = (fill.to_rgba(), outline.to_rgba());

        if let [first, second, third, _] = points {
            let area = ShapeArea {
                x: first.x,
                y: first.y,
                width: second.x - first.x,
                height: third.y - first.y,
            };

            if Self::create_rectangle(area) == points {
                return Command::Rectangle {
                    object,
                    area,
                    fill,
                    outline,
                    outline_width,
                    placement,
                    order,
                };
            }
        }

        if let (Some(first), Some(opposite)) = (points.first(), points.get(points.len() / 2)) {
            let center = Point {
                x: f64::midpoint(first.x, opposite.x),
                y: first.y,
            };
            let radius = first.x - center.x;

            if points.len() == Self::CIRCLE_POINT_COUNT
                && Self::create_circle(center, radius) == points
            {
                return Command::Circle {
                    object,
                    center,
                    radius,
                    fill,
                    outline,
                    outline_width,
                    placement,
                    order,
                };
            }
        }

        Command::Polygon {
            object,
            points: points.to_vec(),
            fill,
            outline,
            outline_width,
            placement,
            order,
        }
    }
}
