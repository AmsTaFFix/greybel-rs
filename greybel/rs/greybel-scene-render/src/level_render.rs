use glam::{Vec2, Vec3};
use greybel_terminal_extension::{
    FrameImage, LevelGeometry, LevelSettings, LevelVertex, ObjectContent, Rgba, SceneFrame,
    SceneObject,
};

/// Draws a `Level` or `Space` scene's view as the message hook's `SceneView` does in the game: backgrounds, then walls,
/// planes and meshes depth-tested and darkened by their light per vertex, then billboards from the farthest to the
/// nearest, then the flash; [`crate::SceneRender`] draws the screen layer over it. Triangles are clipped to the camera's near and far distances and filled by the top-left rule at pixel
/// centers, with perspective-correct texels and light, sampled at the nearest texel.
pub struct LevelRender<'a> {
    frame: &'a SceneFrame,
    view: LevelView,
    pixels: Vec<Rgba>,
    /// The depth of each pixel's nearest wall, plane or mesh, in world units along the camera's direction.
    depths: Vec<f32>,
}

/// Projects world units into scene pixels. Pitch rotates the up and forward vectors; shift offsets the projection
/// center and horizon downward without rotating the camera.
#[derive(Debug, Clone, Copy)]
pub struct LevelView {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    focal: f32,
    horizon: f32,
    center: Vec2,
    settings: LevelSettings,
}

#[derive(Debug, Clone, Copy)]
struct ViewVertex {
    position: Vec3,
    texel: Vec2,
    shade: f32,
}

#[derive(Debug, Clone, Copy)]
struct ScreenVertex {
    position: Vec2,
    inverse_depth: f32,
    texel: Vec2,
    shade: f32,
}

impl LevelView {
    pub const FAR: f32 = 131_072.0;
    /// Near clipping distance in world units.
    pub const NEAR: f32 = 1.0;

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "scene sizes are at most 1024, and the camera is drawn in f32"
    )]
    #[must_use]
    pub fn new(frame: &SceneFrame) -> Self {
        let settings = frame.level;
        let camera = settings.camera;
        let angle = LevelGeometry::to_radians(camera.angle);
        let pitch = LevelGeometry::to_radians(camera.pitch);
        let field_of_view = LevelGeometry::to_radians(camera.field_of_view);
        let (sin, cos) = angle.sin_cos();
        let (pitch_sin, pitch_cos) = pitch.sin_cos();
        let width = frame.area.width as f32;
        let focal = width / 2.0 / (field_of_view / 2.0).tan();
        let shift = camera.shift as f32;

        Self {
            eye: Vec3::new(camera.x as f32, camera.y as f32, camera.z as f32),
            forward: Vec3::new(cos * pitch_cos, sin * pitch_cos, pitch_sin),
            right: Vec3::new(-sin, cos, 0.0),
            up: Vec3::new(-cos * pitch_sin, -sin * pitch_sin, pitch_cos),
            focal,
            horizon: focal * pitch.tan() + shift,
            center: Vec2::new(width / 2.0, frame.area.height as f32 / 2.0 + shift),
            settings,
        }
    }

    #[expect(clippy::cast_possible_truncation, reason = "light is computed in f32")]
    #[must_use]
    pub fn find_light(&self, light: u8, depth: f32) -> f32 {
        let level = f32::from(light) / 255.0;

        if self.settings.fade_distance == 0.0 {
            return level;
        }

        let distance = self.settings.fade_distance as f32;
        let darkest = f32::from(self.settings.fade_level) / 255.0;

        level * (1.0 - (1.0 - darkest) * (depth / distance).clamp(0.0, 1.0))
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is rounded within 0 to 255"
    )]
    #[must_use]
    pub fn find_shade(&self, light: u8, depth: f32) -> u8 {
        (255.0 * (1.0 - self.find_light(light, depth))).round() as u8
    }

    #[must_use]
    pub fn find_depth(&self, point: Vec3) -> f32 {
        (point - self.eye).dot(self.forward)
    }

    fn find_view(&self, point: Vec3) -> Vec3 {
        let offset = point - self.eye;

        Vec3::new(
            offset.dot(self.right),
            offset.dot(self.up),
            offset.dot(self.forward),
        )
    }

    fn project(&self, vertex: ViewVertex) -> ScreenVertex {
        let inverse_depth = 1.0 / vertex.position.z;

        ScreenVertex {
            position: Vec2::new(
                self.center.x + vertex.position.x * self.focal * inverse_depth,
                self.center.y - vertex.position.y * self.focal * inverse_depth,
            ),
            inverse_depth,
            texel: vertex.texel * inverse_depth,
            shade: vertex.shade * inverse_depth,
        }
    }
}

impl<'a> LevelRender<'a> {
    #[must_use]
    pub fn new(frame: &'a SceneFrame) -> Self {
        let count = frame.area.width as usize * frame.area.height as usize;

        Self {
            frame,
            view: LevelView::new(frame),
            pixels: vec![
                Rgba {
                    a: u8::MAX,
                    ..frame.background
                };
                count
            ],
            depths: vec![f32::INFINITY; count],
        }
    }

    #[must_use]
    pub fn render(mut self) -> Vec<Rgba> {
        let frame = self.frame;
        let objects = || frame.objects.iter().map(|entry| &*entry.object);

        for object in objects() {
            if let ObjectContent::Background {
                image,
                turn_width,
                top,
            } = &object.content
                && let Some(image) = frame.images.get(image)
            {
                self.draw_background(image, *turn_width, *top);
            }
        }

        for object in objects() {
            self.draw_surface(object);
        }

        let mut billboards: Vec<(f32, &SceneObject)> = objects()
            .filter_map(|object| match object.content {
                ObjectContent::Billboard { z, .. } => Some((
                    self.view
                        .find_depth(Self::to_world(object.placement.x, object.placement.y, z)),
                    object,
                )),
                _ => None,
            })
            .collect();

        billboards.sort_by(|a, b| b.0.total_cmp(&a.0));

        for (depth, object) in billboards {
            self.draw_billboard(object, depth);
        }

        self.draw_flash();

        self.pixels
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "texel and pixel coordinates are within the image and the scene, drawn in f32"
    )]
    fn draw_background(&mut self, image: &FrameImage, turn_width: u32, top: f64) {
        let width = self.frame.area.width;
        let height = self.frame.area.height;
        let top = top as f32 + self.view.horizon;
        let camera = self.view.settings.camera;
        let turns = camera.angle / 360.0;
        let angle = (turns - turns.floor()) as f32;
        let field_of_view = (camera.field_of_view / 360.0) as f32;

        for y in 0..height {
            let row = y as f32 + 0.5 - top;

            if row < 0.0 || row >= image.height as f32 {
                continue;
            }

            for x in 0..width {
                let share = (x as f32 + 0.5) / width as f32 - 0.5;
                let column = turn_width as f32 * (angle + field_of_view * share);
                let texel = Self::read_texel(image, column, row);
                let pixel = y as usize * width as usize + x as usize;

                self.pixels[pixel] = Self::blend(texel, self.pixels[pixel]);
            }
        }
    }

    fn draw_surface(&mut self, object: &SceneObject) {
        let fade = self.view.settings.fade_distance;
        let (image, triangles) = match &object.content {
            ObjectContent::Wall {
                image,
                start,
                end,
                bottom,
                top,
                u,
                v,
            } => (
                image,
                LevelGeometry::split_wall(*start, *end, *bottom, *top, [*u, *v], fade),
            ),
            ObjectContent::Plane {
                image,
                points,
                z,
                u,
                v,
            } => (
                image,
                LevelGeometry::split_plane(points, *z, [*u, *v], fade),
            ),
            ObjectContent::Mesh {
                image,
                vertices,
                triangles,
                z,
                pitch,
                roll,
            } => (
                image,
                LevelGeometry::list_mesh_triangles(
                    &LevelGeometry::place_mesh(vertices, &object.placement, *z, *pitch, *roll),
                    triangles,
                ),
            ),
            _ => return,
        };
        let Some(image) = self.frame.images.get(image) else {
            return;
        };

        for triangle in triangles {
            let corners = triangle.map(|vertex| self.to_view_vertex(vertex, object.light));

            for part in Self::clip(&corners) {
                let screen = part.map(|vertex| self.view.project(vertex));

                self.fill(screen, |render, pixel, depth, texel, shade| {
                    if depth > render.depths[pixel] {
                        return;
                    }

                    let color = Self::read_texel(image, texel.x, texel.y);
                    let brightness = 1.0 - shade / 255.0;

                    render.depths[pixel] = depth;
                    render.pixels[pixel] = Rgba {
                        r: Self::to_byte(f32::from(color.r) * brightness),
                        g: Self::to_byte(f32::from(color.g) * brightness),
                        b: Self::to_byte(f32::from(color.b) * brightness),
                        a: u8::MAX,
                    };
                });
            }
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "texel coordinates are within the image, and the billboard is drawn in f32"
    )]
    fn draw_billboard(&mut self, object: &SceneObject, depth: f32) {
        let ObjectContent::Billboard {
            image, source, z, ..
        } = &object.content
        else {
            return;
        };
        let Some(image) = self.frame.images.get(image) else {
            return;
        };
        let pivot = object.content.pivot(image.pivot);
        let position = Self::to_world(object.placement.x, object.placement.y, *z);
        let scale = Vec2::new(
            object.placement.scale_x as f32,
            object.placement.scale_y as f32,
        );
        let pivot = Vec2::new(pivot.x as f32, pivot.y as f32);
        let gray = (255.0 * self.view.find_light(object.light, depth)).round();
        let color = Rgba {
            r: Self::multiply(gray, object.tint.r),
            g: Self::multiply(gray, object.tint.g),
            b: Self::multiply(gray, object.tint.b),
            a: object.tint.a,
        };
        let right = self.view.right;
        let corner = |column: f32, row: f32| {
            let offset = (Vec2::new(column, row) - pivot) * scale;
            let world = position + right * offset.x - Vec3::Z * offset.y;

            ViewVertex {
                position: self.view.find_view(world),
                texel: Vec2::new(source.x as f32 + column, source.y as f32 + row),
                shade: 0.0,
            }
        };
        let (width, height) = (source.width as f32, source.height as f32);
        let quad = [
            corner(0.0, 0.0),
            corner(width, 0.0),
            corner(width, height),
            corner(0.0, height),
        ];
        let limits = [
            source.x as f32,
            source.y as f32,
            (source.x as f32 + width).next_down(),
            (source.y as f32 + height).next_down(),
        ];

        for triangle in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
            for part in Self::clip(&triangle) {
                let screen = part.map(|vertex| self.view.project(vertex));

                self.fill(screen, |render, pixel, depth, texel, _| {
                    if depth > render.depths[pixel] {
                        return;
                    }

                    let texel = Self::read_texel(
                        image,
                        texel.x.clamp(limits[0], limits[2]),
                        texel.y.clamp(limits[1], limits[3]),
                    );
                    let pixel_color = Rgba {
                        r: Self::multiply(f32::from(texel.r), color.r),
                        g: Self::multiply(f32::from(texel.g), color.g),
                        b: Self::multiply(f32::from(texel.b), color.b),
                        a: Self::multiply(f32::from(texel.a), color.a),
                    };

                    render.pixels[pixel] = Self::blend(pixel_color, render.pixels[pixel]);
                });
            }
        }
    }

    fn draw_flash(&mut self) {
        let flash = self.view.settings.flash;

        if flash.a == 0 {
            return;
        }

        for pixel in &mut self.pixels {
            *pixel = Self::blend(flash, *pixel);
        }
    }

    fn to_view_vertex(&self, vertex: LevelVertex, light: u8) -> ViewVertex {
        let position = Vec3::from_array(vertex.position);

        ViewVertex {
            position: self.view.find_view(position),
            texel: Vec2::from_array(vertex.texel),
            shade: f32::from(self.view.find_shade(light, self.view.find_depth(position))),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "the bounds are clamped to the scene"
    )]
    fn fill(
        &mut self,
        corners: [ScreenVertex; 3],
        mut draw: impl FnMut(&mut Self, usize, f32, Vec2, f32),
    ) {
        let [a, b, c] = corners;
        let area = Self::cross(a.position, b.position, c.position);

        if area == 0.0 || !area.is_finite() {
            return;
        }

        let (b, c) = if area < 0.0 { (c, b) } else { (b, c) };
        let area = area.abs();
        let width = self.frame.area.width;
        let height = self.frame.area.height;
        let low = a.position.min(b.position).min(c.position);
        let high = a.position.max(b.position).max(c.position);
        let left = (low.x - 0.5).ceil().max(0.0) as u32;
        let right = ((high.x - 0.5).floor() + 1.0).clamp(0.0, width as f32) as u32;
        let top = (low.y - 0.5).ceil().max(0.0) as u32;
        let bottom = ((high.y - 0.5).floor() + 1.0).clamp(0.0, height as f32) as u32;
        let edges = [(b, c), (c, a), (a, b)];

        for y in top..bottom {
            for x in left..right {
                let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let mut weights = [0.0; 3];
                let mut is_inside = true;

                for (index, (from, to)) in edges.iter().enumerate() {
                    let weight = Self::cross(from.position, to.position, point);

                    if weight < 0.0
                        || (weight == 0.0 && !Self::is_top_left(from.position, to.position))
                    {
                        is_inside = false;

                        break;
                    }

                    weights[index] = weight / area;
                }

                if !is_inside {
                    continue;
                }

                let inverse_depth = weights[0] * a.inverse_depth
                    + weights[1] * b.inverse_depth
                    + weights[2] * c.inverse_depth;
                let depth = 1.0 / inverse_depth;
                let texel =
                    (a.texel * weights[0] + b.texel * weights[1] + c.texel * weights[2]) * depth;
                let shade =
                    (a.shade * weights[0] + b.shade * weights[1] + c.shade * weights[2]) * depth;

                draw(
                    self,
                    y as usize * width as usize + x as usize,
                    depth,
                    texel,
                    shade,
                );
            }
        }
    }

    fn cross(a: Vec2, b: Vec2, point: Vec2) -> f32 {
        (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x)
    }

    #[expect(
        clippy::float_cmp,
        reason = "an edge is horizontal only when both ends are on the same row"
    )]
    fn is_top_left(from: Vec2, to: Vec2) -> bool {
        (from.y == to.y && to.x > from.x) || to.y < from.y
    }

    fn clip(triangle: &[ViewVertex; 3]) -> Vec<[ViewVertex; 3]> {
        let mut polygon = triangle.to_vec();

        for (limit, is_near) in [(LevelView::NEAR, true), (LevelView::FAR, false)] {
            let is_inside = |vertex: &ViewVertex| {
                if is_near {
                    vertex.position.z >= limit
                } else {
                    vertex.position.z <= limit
                }
            };
            let mut inside = Vec::with_capacity(polygon.len() + 1);

            for (index, current) in polygon.iter().enumerate() {
                let next = &polygon[(index + 1) % polygon.len()];

                if is_inside(current) {
                    inside.push(*current);
                }

                if is_inside(current) != is_inside(next) {
                    let share =
                        (limit - current.position.z) / (next.position.z - current.position.z);

                    inside.push(ViewVertex {
                        position: current.position.lerp(next.position, share),
                        texel: current.texel.lerp(next.texel, share),
                        shade: current.shade + (next.shade - current.shade) * share,
                    });
                }
            }

            polygon = inside;

            if polygon.len() < 3 {
                return Vec::new();
            }
        }

        (1..polygon.len() - 1)
            .map(|index| [polygon[0], polygon[index], polygon[index + 1]])
            .collect()
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "texel coordinates wrap within the image"
    )]
    fn read_texel(image: &FrameImage, u: f32, v: f32) -> Rgba {
        let x = (u.floor() as i64).rem_euclid(i64::from(image.width)) as usize;
        let y = (v.floor() as i64).rem_euclid(i64::from(image.height)) as usize;

        image.colors[y * image.width as usize + x]
    }

    /// Matches `Sprites/Default` alpha blending.
    pub(crate) fn blend(color: Rgba, below: Rgba) -> Rgba {
        let alpha = f32::from(color.a) / 255.0;
        let mix = |top: u8, bottom: u8| {
            Self::to_byte(f32::from(top) * alpha + f32::from(bottom) * (1.0 - alpha))
        };

        Rgba {
            r: mix(color.r, below.r),
            g: mix(color.g, below.g),
            b: mix(color.b, below.b),
            a: u8::MAX,
        }
    }

    fn multiply(value: f32, factor: u8) -> u8 {
        Self::to_byte(value * f32::from(factor) / 255.0)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is clamped to 0 to 255"
    )]
    fn to_byte(value: f32) -> u8 {
        value.round().clamp(0.0, 255.0) as u8
    }

    #[expect(clippy::cast_possible_truncation, reason = "the level is drawn in f32")]
    fn to_world(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x as f32, y as f32, z as f32)
    }
}
