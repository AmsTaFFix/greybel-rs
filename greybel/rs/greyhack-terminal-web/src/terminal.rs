use greybel_io::{Output, TextScreen};
use greybel_scene_render::SceneRender;
use greybel_terminal_extension::{self as extension, DockSide, RegionLayout, TerminalSize};
use greyhack_terminal_text::{RgbaImage, TerminalImage, TerminalView};
use greyhack_text_mesh_assets::{AtlasFile, TERMINAL_TEXT, TERMINAL_THEME};
use text_mesh_core::LineSplitRule;
use text_mesh_webgl::{MeshMaterial, Projection, SamplePattern, SdfUniforms};
use typedef_core::Bytes;

use crate::protocol::terminal::{
    Atlas, Color, DistanceField, Frame, Image, Material, Mesh, Region, Scene, ScenePlacement,
    TextureFailure, TextureSet, Vector2, Vector4, Viewport,
};

#[derive(Debug, Clone)]
pub struct Terminal {
    screen: TextScreen,
    view: TerminalView,
    is_region_collapsed: bool,
    /// Configured terminal dimensions; program `Resize` commands override them.
    size: Option<TerminalSize>,
}

/// Terminal bounds relative to the canvas, in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TerminalPlace {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Terminal {
    #[must_use]
    pub fn new() -> Self {
        Self {
            screen: TextScreen::default(),
            view: TerminalView::new(1.0, 1.0),
            is_region_collapsed: false,
            size: None,
        }
    }

    #[must_use]
    pub const fn view(&self) -> &TerminalView {
        &self.view
    }

    pub fn show(&mut self, output: &[Output]) -> String {
        let scroll_lock_before = self.screen.is_scroll_lock_active();

        self.screen.apply(output);

        let scroll_lock_after = self.screen.is_scroll_lock_active();

        if scroll_lock_after {
            self.view.set_follow(false);
        } else if scroll_lock_before {
            self.view.set_follow(true);
        }

        let text = self.screen.text();

        self.view.set_text(&text);

        text
    }

    pub fn show_screen(&mut self, output: &[Output]) -> String {
        self.screen = TextScreen::default();
        self.view.set_follow(true);

        self.show(output)
    }

    pub fn set_split_rule(&mut self, split_rule: LineSplitRule) {
        self.view.set_split_rule(split_rule);
        self.view.set_text(&self.screen.text());
    }

    pub const fn set_region_collapse(&mut self, is_collapsed: bool) {
        self.is_region_collapsed = is_collapsed;
    }

    pub const fn set_size(&mut self, size: Option<TerminalSize>) {
        self.size = size;
    }

    /// Centers a smaller terminal and clips a larger terminal away from its text area, at integer CSS pixels.
    #[expect(
        clippy::cast_precision_loss,
        reason = "terminal sizes are far below 2^24 CSS pixels"
    )]
    fn place(&self, region_layout: &RegionLayout, width: f32, height: f32) -> TerminalPlace {
        let Some(size) = self.size.map(|size| self.screen.size().unwrap_or(size)) else {
            return TerminalPlace {
                x: 0.0,
                y: 0.0,
                width,
                height,
            };
        };
        let (terminal_width, terminal_height) =
            ((size.width as f32).max(1.0), (size.height as f32).max(1.0));

        let y = if height >= terminal_height {
            ((height - terminal_height) / 2.0).floor()
        } else if region_layout.scene.is_some() && region_layout.dock == DockSide::Bottom {
            0.0
        } else {
            height - terminal_height
        };

        TerminalPlace {
            x: ((width - terminal_width) / 2.0).floor(),
            y,
            width: terminal_width,
            height: terminal_height,
        }
    }

    pub fn scroll_by(&mut self, delta: f32) {
        self.view.scroll_by(delta);
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Viewport dimensions are clamped positive and converted to integer physical pixels"
    )]
    pub fn draw(&mut self, viewport: &Viewport) -> Scene {
        let (width, height) = (viewport.width.max(1.0), viewport.height.max(1.0));
        let region_layout = self.screen.scene_model().region_layout();
        let place = self.place(&region_layout, width, height);
        let region_layout = region_layout.fit_to(place.width, place.height);
        let region = self.find_region(&region_layout, place.width, place.height);

        self.view.resize_region(place.width, place.height, &region);

        let projection = Projection {
            width,
            height,
            pixel_ratio: viewport.pixel_ratio,
        };
        let mut matrix = projection.matrix();

        matrix[12] += 2.0 * place.x / width;
        matrix[13] -= 2.0 * place.y / height;

        let [screen_width, screen_height] = projection.screen();
        let background = TERMINAL_THEME.background;
        let frame = Frame {
            width: screen_width.max(1.0) as u32,
            height: screen_height.max(1.0) as u32,
            projection: matrix.to_vec(),
            samples: SamplePattern::offsets(TerminalView::SAMPLE_COUNT)
                .iter()
                .map(|&[x, y]| Vector2 {
                    x: x * viewport.pixel_ratio,
                    y: -y * viewport.pixel_ratio,
                })
                .collect(),
            anisotropy: TerminalView::ANISOTROPY,
            background: Color {
                r: background.r,
                g: background.g,
                b: background.b,
                a: background.a,
            },
        };
        let meshes = self
            .view
            .meshes()
            .into_iter()
            .filter(|mesh| mesh.vertex_count() > 0)
            .map(|mesh| Mesh {
                material: Self::convert_material(mesh.material),
                vertices: Bytes(mesh.vertex_data()),
            })
            .collect();

        Scene {
            frame,
            meshes,
            placements: Self::convert_placements(&region_layout),
            region: Some(Self::convert_region(&region, place)),
        }
    }

    fn find_region(
        &self,
        region_layout: &RegionLayout,
        width: f32,
        height: f32,
    ) -> extension::Region {
        if self.is_region_collapsed {
            region_layout.collapsed_region_for(width, height)
        } else {
            region_layout.region_for(width, height)
        }
    }

    fn convert_region(region: &extension::Region, place: TerminalPlace) -> Region {
        Region {
            x: place.x,
            y: region.y + place.y,
            width: region.width,
            height: region.height,
            text_y: region.text_y + place.y,
            text_height: region.text_height,
        }
    }

    /// Terminal protocol placements require integer UI pixel positions.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a scene's position is within ±65,536 UI pixels"
    )]
    fn convert_placements(region_layout: &RegionLayout) -> Vec<ScenePlacement> {
        let Some(frame) = &region_layout.scene else {
            return Vec::new();
        };
        let pixels = SceneRender::pixels(frame);
        let mut rgba = Vec::with_capacity(pixels.len() * 4);

        for color in pixels.iter() {
            rgba.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }

        vec![ScenePlacement {
            id: 1,
            version: frame.version,
            x: frame.area.x.round() as i32,
            y: frame.area.y.round() as i32,
            width: frame.area.width,
            height: frame.area.height,
            scale: frame.scale,
            rgba: Bytes(rgba),
        }]
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Image rows are clamped to the image before conversion"
    )]
    pub fn paint(&mut self, viewport: &Viewport) -> Image {
        let (width, height) = (viewport.width.max(1.0), viewport.height.max(1.0));
        let region_layout = self.screen.scene_model().region_layout();
        let place = self.place(&region_layout, width, height);
        let region_layout = region_layout.fit_to(place.width, place.height);
        let region = self.find_region(&region_layout, place.width, place.height);

        self.view.resize_region(place.width, place.height, &region);

        let mut image = TerminalImage::draw(&self.view, viewport.pixel_ratio);
        let row_bytes = image.width as usize * 4;
        let to_row = |y: f32| {
            ((y * viewport.pixel_ratio).round().max(0.0) as usize).min(image.height as usize)
        };
        let background = TERMINAL_THEME.background;
        let text_top = to_row(region.text_y);
        let text_bottom = to_row(region.text_y + region.text_height).max(text_top);
        let (above, text) = image.rgba.split_at_mut(text_top * row_bytes);
        let below = &mut text[(text_bottom - text_top) * row_bytes..];

        for pixel in above
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .chain(below.as_chunks_mut::<4>().0)
        {
            *pixel = [background.r, background.g, background.b, background.a];
        }

        if !self.is_region_collapsed {
            SceneRender::compose(
                &region_layout,
                &mut image.rgba,
                image.width,
                image.height,
                viewport.pixel_ratio,
            );
        }

        if place.x != 0.0 || place.y != 0.0 {
            image = Self::create_frame_image(&image, place, width, height, viewport.pixel_ratio);
        }

        Image {
            width: image.width,
            height: image.height,
            rgba: Bytes(image.rgba),
            placements: Self::convert_placements(&region_layout),
            region: Some(Self::convert_region(&region, place)),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "canvas and terminal images are far below 2^31 physical pixels"
    )]
    fn create_frame_image(
        image: &RgbaImage,
        place: TerminalPlace,
        width: f32,
        height: f32,
        pixel_ratio: f32,
    ) -> RgbaImage {
        let [canvas_width, canvas_height] = Projection {
            width,
            height,
            pixel_ratio,
        }
        .screen()
        .map(|size| size.max(1.0) as u32);
        let background = TERMINAL_THEME.background;
        let mut rgba = [background.r, background.g, background.b, background.a]
            .repeat(canvas_width as usize * canvas_height as usize);
        let left = (place.x * pixel_ratio).round() as i64;
        let top = (place.y * pixel_ratio).round() as i64;
        let first_column = left.max(0);
        let last_column = (left + i64::from(image.width)).min(i64::from(canvas_width));

        if first_column < last_column {
            let row_bytes = (last_column - first_column) as usize * 4;

            for row in top.max(0)..(top + i64::from(image.height)).min(i64::from(canvas_height)) {
                let source = ((row - top) as usize * image.width as usize
                    + (first_column - left) as usize)
                    * 4;
                let target = (row as usize * canvas_width as usize + first_column as usize) * 4;

                rgba[target..target + row_bytes]
                    .copy_from_slice(&image.rgba[source..source + row_bytes]);
            }
        }

        RgbaImage {
            width: canvas_width,
            height: canvas_height,
            rgba,
        }
    }

    pub fn load_textures() -> Result<TextureSet, TextureFailure> {
        let mut atlases = Vec::new();

        for (font, asset) in TERMINAL_TEXT.font_set.fonts.iter().enumerate() {
            for index in 0..asset.atlas.map_or(0, |atlas| atlas.count) {
                let file = AtlasFile::find(&asset.name, index).ok_or_else(|| {
                    TextureFailure::MissingAtlas {
                        font: asset.name.to_string(),
                        index,
                    }
                })?;

                atlases.push(Atlas {
                    font: u32::try_from(font).expect("the font index fits u32"),
                    index,
                    width: u32::from(file.width),
                    height: u32::from(file.height),
                    alpha: Bytes::from(file.alpha),
                });
            }
        }

        let sheet = TERMINAL_TEXT.sprite_sheet;

        Ok(TextureSet {
            atlases,
            sprite_sheet: Image {
                width: u32::from(sheet.width),
                height: u32::from(sheet.height),
                rgba: Bytes::from(sheet.rgba),
                placements: Vec::new(),
                region: None,
            },
        })
    }

    fn convert_material(material: MeshMaterial) -> Material {
        let Some((font, atlas)) = material.font() else {
            return Material::Sprites;
        };

        Material::Font {
            font: u32::try_from(font).expect("the font index fits u32"),
            atlas,
            uniforms: SdfUniforms::from_mesh_material(&TERMINAL_TEXT.font_set, material).map(
                |uniforms| {
                    let vector2 = |[x, y]: [f32; 2]| Vector2 { x, y };
                    let vector4 = |[x, y, z, w]: [f32; 4]| Vector4 { x, y, z, w };

                    DistanceField {
                        face_color: vector4(uniforms.face_color),
                        outline_color: vector4(uniforms.outline_color),
                        gradient_scale: uniforms.gradient_scale,
                        sharpness: uniforms.sharpness,
                        weight_normal: uniforms.weight_normal,
                        weight_bold: uniforms.weight_bold,
                        face_dilate: uniforms.face_dilate,
                        scale_ratio_a: uniforms.scale_ratio_a,
                        outline_width: uniforms.outline_width,
                        outline_softness: uniforms.outline_softness,
                        scale: vector2(uniforms.scale),
                        vertex_offset: vector2(uniforms.vertex_offset),
                    }
                },
            ),
        }
    }
}
