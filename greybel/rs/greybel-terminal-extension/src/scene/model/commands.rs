use super::{SceneModel, SceneState};
use crate::{
    BlendPixel, Command, DockSide, FrameImage, LevelSettings, Point, Rgba, SceneCamera, SceneFrame,
    SceneKind, SceneRectangle,
};

#[derive(Clone, Copy, PartialEq)]
struct SceneView {
    kind: SceneKind,
    area: SceneRectangle,
    scale: f64,
    background: Rgba,
    camera: SceneCamera,
    level: LevelSettings,
}

impl SceneModel {
    /// Serializes the model, preserving the shown frame before applying subsequent scene changes.
    #[must_use]
    pub fn to_commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();

        match (&self.scene, &self.frame) {
            (Some(scene), Some(frame)) if self.is_dirty => {
                let frame_palette_length = Self::write_frame(frame, &mut commands);

                for object in &frame.objects {
                    commands.push(Command::DestroyObject { object: object.id });
                }

                for &id in frame.images.keys() {
                    if !self.images.contains_key(&id) {
                        commands.push(Command::DestroyImage { image: id });
                    }
                }

                self.write_images(frame_palette_length, &mut commands);
                self.write_dock(&mut commands);
                SceneView::from_frame(frame)
                    .write_changes(&SceneView::from_scene(scene), &mut commands);
                scene.write_objects(&mut commands);
            }
            (scene, frame) => {
                self.write_images(0, &mut commands);
                self.write_dock(&mut commands);

                if let Some(scene) = scene {
                    SceneView::from_scene(scene).write_creation(&mut commands);
                    scene.write_objects(&mut commands);

                    if frame.is_some() {
                        commands.push(Command::Show);
                    }
                }
            }
        }

        commands
    }

    /// A palette never shrinks, so the entries past the model's palette that a frame's palette of
    /// `frame_palette_length` colors set become transparent, as indices outside a palette draw.
    fn write_images(&self, frame_palette_length: usize, commands: &mut Vec<Command>) {
        let mut colors: Vec<u32> = self
            .palette
            .colors()
            .iter()
            .map(|color| color.to_rgba())
            .collect();

        if colors.len() < frame_palette_length {
            colors.resize(frame_palette_length, Rgba::TRANSPARENT.to_rgba());
        }

        if !colors.is_empty() {
            commands.push(Command::Palette { first: 0, colors });
        }

        for (&id, image) in &self.images {
            commands.extend(image.to_commands(id));
        }
    }

    fn write_dock(&self, commands: &mut Vec<Command>) {
        if self.dock != DockSide::Top {
            commands.push(Command::Dock { side: self.dock });
        }
    }

    fn write_frame(frame: &SceneFrame, commands: &mut Vec<Command>) -> usize {
        let mut transparent_colors: Vec<u32> = Vec::new();
        let mut uploads = Vec::new();

        for (&id, image) in &frame.images {
            uploads.push(Self::create_frame_image(id, image, &mut transparent_colors));
        }

        if transparent_colors.is_empty() {
            transparent_colors.push(Rgba::TRANSPARENT.to_rgba());
        }

        let palette_length = transparent_colors.len();

        commands.push(Command::Palette {
            first: 0,
            colors: transparent_colors,
        });
        commands.extend(uploads);
        SceneView::from_frame(frame).write_creation(commands);

        for object in &frame.objects {
            commands.extend(object.object.to_commands(object.id));
        }

        commands.push(Command::Show);

        palette_length
    }

    fn create_frame_image(
        id: u32,
        image: &FrameImage,
        transparent_colors: &mut Vec<u32>,
    ) -> Command {
        let mut pixels = Vec::with_capacity(image.colors.len());
        let mut blends = Vec::new();

        for (pixel, color) in image.colors.iter().enumerate() {
            if color.a == 0 {
                let rgba = color.to_rgba();
                let index = match transparent_colors.iter().position(|&entry| entry == rgba) {
                    Some(index) => index,
                    None if transparent_colors.len() < Self::PALETTE_LIMIT => {
                        transparent_colors.push(rgba);

                        transparent_colors.len() - 1
                    }
                    None => 0,
                };

                pixels.push(u16::try_from(index).expect("a palette has at most 4096 colors"));
            } else {
                pixels.push(0);
                blends.push(BlendPixel {
                    pixel: u32::try_from(pixel).expect("an image has at most 1024 × 1024 pixels"),
                    color: color.to_rgba(),
                });
            }
        }

        Command::ShadedImage {
            image: id,
            width: image.width,
            height: image.height,
            has_pivot: image.pivot.is_some(),
            pivot: image.pivot.unwrap_or(Point { x: 0.0, y: 0.0 }),
            is_wide: false,
            pixels,
            shades: Vec::new(),
            blends,
        }
    }
}

impl SceneState {
    fn write_objects(&self, commands: &mut Vec<Command>) {
        for (&id, object) in &self.objects {
            commands.extend(object.to_commands(id));
        }
    }
}

impl SceneView {
    const fn from_scene(scene: &SceneState) -> Self {
        Self {
            kind: scene.kind,
            area: scene.area,
            scale: scene.scale,
            background: scene.background,
            camera: scene.camera,
            level: scene.level,
        }
    }

    fn from_frame(frame: &SceneFrame) -> Self {
        Self {
            kind: frame.kind,
            area: frame.area,
            scale: f64::from(frame.scale),
            background: frame.background,
            camera: frame.camera,
            level: frame.level,
        }
    }

    fn write_creation(&self, commands: &mut Vec<Command>) {
        commands.push(Command::Scene {
            kind: self.kind,
            area: self.area,
            scale: self.scale,
            background: self.background.to_rgba(),
        });

        let initial = Self {
            camera: SceneCamera {
                x: SceneModel::compute_center(self.area.width),
                y: SceneModel::compute_center(self.area.height),
                zoom: 1.0,
            },
            level: LevelSettings::DEFAULT,
            ..*self
        };

        initial.write_settings(self, commands);
    }

    fn write_changes(&self, target: &Self, commands: &mut Vec<Command>) {
        if self.area != target.area || self.scale.to_bits() != target.scale.to_bits() {
            commands.push(Command::SceneArea {
                area: target.area,
                scale: target.scale,
            });
        }

        self.write_settings(target, commands);
    }

    fn write_settings(&self, target: &Self, commands: &mut Vec<Command>) {
        let camera = target.camera;

        if camera != self.camera {
            commands.push(Command::Camera {
                x: camera.x,
                y: camera.y,
                zoom: camera.zoom,
            });
        }

        let level = target.level;
        let view = level.camera;

        if view != self.level.camera {
            commands.push(Command::LevelCamera {
                x: view.x,
                y: view.y,
                z: view.z,
                angle: view.angle,
                pitch: view.pitch,
                field_of_view: view.field_of_view,
                shift: view.shift,
            });
        }

        if (level.fade_distance, level.fade_level)
            != (self.level.fade_distance, self.level.fade_level)
        {
            commands.push(Command::Fade {
                distance: level.fade_distance,
                level: level.fade_level,
            });
        }

        if level.flash != self.level.flash {
            commands.push(Command::Flash {
                color: level.flash.to_rgba(),
            });
        }
    }
}
