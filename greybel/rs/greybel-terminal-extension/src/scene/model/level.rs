use std::sync::Arc;

use super::SceneModel;
use crate::{
    Command, CommandError, LevelCamera, ObjectContent, Placement, Point, Rgba, SceneObject,
    SpacePlace,
};

impl SceneModel {
    pub const FIELD_OF_VIEW_LIMIT: f64 = 120.0;
    pub const FIELD_OF_VIEW_MINIMUM: f64 = 30.0;
    pub const PITCH_LIMIT: f64 = 85.0;
    pub const TURN_WIDTH_LIMIT: u32 = 1 << 24;
    pub const VERTEX_LIMIT: usize = 65_536;

    pub(super) fn apply_level(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Fade { distance, level } => self.set_fade(*distance, *level),
            Command::Flash { color } => {
                self.find_scene()?.level.flash = Rgba::from_rgba(*color);

                Ok(())
            }
            Command::LevelCamera {
                x,
                y,
                z,
                angle,
                pitch,
                field_of_view,
                shift,
            } => {
                for value in [x, y, z] {
                    Self::check_position(*value)?;
                }

                Self::check_angle(*angle)?;

                if !(-Self::PITCH_LIMIT..=Self::PITCH_LIMIT).contains(pitch) {
                    return Err(CommandError::Pitch(*pitch));
                }

                if !(Self::FIELD_OF_VIEW_MINIMUM..=Self::FIELD_OF_VIEW_LIMIT)
                    .contains(field_of_view)
                {
                    return Err(CommandError::FieldOfView(*field_of_view));
                }

                let scene = self.find_scene()?;

                Self::check_shift(*shift, scene.area.height)?;
                scene.level.camera = LevelCamera {
                    x: *x,
                    y: *y,
                    z: *z,
                    angle: *angle,
                    pitch: *pitch,
                    field_of_view: *field_of_view,
                    shift: *shift,
                };

                Ok(())
            }
            Command::Light { object, level } => {
                self.find_content(*object, "wall, plane, mesh or billboard", |content| {
                    matches!(
                        content,
                        ObjectContent::Wall { .. }
                            | ObjectContent::Plane { .. }
                            | ObjectContent::Mesh { .. }
                            | ObjectContent::Billboard { .. }
                    )
                })?;

                self.change_object(*object, |change| change.light = *level)
            }
            Command::LevelPlaceBatch { places } => {
                for place in places {
                    for value in [place.x, place.y, place.z] {
                        Self::check_position(value)?;
                    }

                    self.find_content(place.object, "billboard", |content| {
                        matches!(content, ObjectContent::Billboard { .. })
                    })?;
                }

                let scene = self.find_scene()?;

                for place in places {
                    if let Some(object) = scene.objects.get_mut(&place.object) {
                        let change = Arc::make_mut(object);

                        change.placement.x = place.x;
                        change.placement.y = place.y;

                        if let ObjectContent::Billboard { z, .. } = &mut change.content {
                            *z = place.z;
                        }
                    }
                }

                Ok(())
            }
            Command::SpacePlaceBatch { places } => self.place_meshes(places),
            _ => match self.create_level_object(command)? {
                Some((id, object)) => self.add_object(id, object),
                None => Ok(()),
            },
        }
    }

    fn set_fade(&mut self, distance: f64, level: u8) -> Result<(), CommandError> {
        Self::check_extent(distance)?;

        let scene = self.find_scene()?;
        let triangle_count = scene
            .objects
            .values()
            .map(|object| object.triangle_count(distance))
            .fold(0, u64::saturating_add);

        if triangle_count > Self::TRIANGLE_LIMIT {
            return Err(CommandError::TriangleLimit);
        }

        scene.triangle_count = triangle_count;
        scene.level.fade_distance = distance;
        scene.level.fade_level = level;

        Ok(())
    }

    fn create_level_object(
        &self,
        command: &Command,
    ) -> Result<Option<(u32, SceneObject)>, CommandError> {
        let (id, content, placement, light) = match command {
            Command::Wall {
                object,
                image,
                x0,
                y0,
                x1,
                y1,
                bottom,
                top,
                u,
                v,
                light,
            } => {
                Self::check_image(&self.images, *image)?;

                for value in [x0, y0, x1, y1, bottom, top, u, v] {
                    Self::check_position(*value)?;
                }

                if bottom > top {
                    return Err(CommandError::WallHeight {
                        bottom: *bottom,
                        top: *top,
                    });
                }

                (
                    *object,
                    ObjectContent::Wall {
                        image: *image,
                        start: Point { x: *x0, y: *y0 },
                        end: Point { x: *x1, y: *y1 },
                        bottom: *bottom,
                        top: *top,
                        u: *u,
                        v: *v,
                    },
                    Self::IDENTITY,
                    *light,
                )
            }
            Command::Plane {
                object,
                image,
                points,
                z,
                u,
                v,
                light,
            } => {
                Self::check_image(&self.images, *image)?;
                Self::check_polygon(points)?;

                for value in [z, u, v] {
                    Self::check_position(*value)?;
                }

                (
                    *object,
                    ObjectContent::Plane {
                        image: *image,
                        points: points.clone(),
                        z: *z,
                        u: *u,
                        v: *v,
                    },
                    Self::IDENTITY,
                    *light,
                )
            }
            Command::Billboard { .. } => return self.create_billboard(command),
            Command::Mesh { .. } => return self.create_mesh(command),
            Command::Background {
                object,
                image,
                turn_width,
                top,
            } => (
                *object,
                self.create_background(*image, *turn_width, *top)?,
                Self::IDENTITY,
                u8::MAX,
            ),
            _ => return Ok(None),
        };
        let mut object = SceneObject::new(content, placement, 0);

        object.light = light;

        Ok(Some((id, object)))
    }

    fn create_billboard(
        &self,
        command: &Command,
    ) -> Result<Option<(u32, SceneObject)>, CommandError> {
        let Command::Billboard {
            object,
            image,
            source,
            has_pivot,
            pivot,
            x,
            y,
            z,
            scale_x,
            scale_y,
            light,
        } = command
        else {
            return Ok(None);
        };

        self.check_source(*image, *source)?;
        Self::check_point(*pivot)?;
        Self::check_position(*z)?;

        let placement = Placement {
            x: *x,
            y: *y,
            rotation: 0.0,
            scale_x: *scale_x,
            scale_y: *scale_y,
        };

        Self::check_placement(&placement)?;

        let mut billboard = SceneObject::new(
            ObjectContent::Billboard {
                image: *image,
                source: *source,
                pivot: *pivot,
                has_pivot: *has_pivot,
                z: *z,
            },
            placement,
            0,
        );

        billboard.light = *light;

        Ok(Some((*object, billboard)))
    }

    fn create_background(
        &self,
        image: u32,
        turn_width: u32,
        top: f64,
    ) -> Result<ObjectContent, CommandError> {
        Self::check_image(&self.images, image)?;
        Self::check_position(top)?;

        if turn_width == 0 || turn_width > Self::TURN_WIDTH_LIMIT {
            return Err(CommandError::TurnWidth(turn_width));
        }

        Ok(ObjectContent::Background {
            image,
            turn_width,
            top,
        })
    }

    fn place_meshes(&mut self, places: &[SpacePlace]) -> Result<(), CommandError> {
        for place in places {
            for value in [place.x, place.y, place.z] {
                Self::check_position(value)?;
            }

            self.find_content(place.object, "mesh", |content| {
                matches!(content, ObjectContent::Mesh { .. })
            })?;
        }

        let scene = self.find_scene()?;

        for place in places {
            if let Some(object) = scene.objects.get_mut(&place.object) {
                let change = Arc::make_mut(object);

                change.placement.x = place.x;
                change.placement.y = place.y;
                change.placement.rotation = place.yaw;

                if let ObjectContent::Mesh { z, pitch, roll, .. } = &mut change.content {
                    *z = place.z;
                    *pitch = place.pitch;
                    *roll = place.roll;
                }
            }
        }

        Ok(())
    }

    fn create_mesh(&self, command: &Command) -> Result<Option<(u32, SceneObject)>, CommandError> {
        let Command::Mesh {
            object,
            image,
            vertices,
            triangles,
            x,
            y,
            z,
            yaw,
            pitch,
            roll,
            scale,
            light,
        } = command
        else {
            return Ok(None);
        };

        Self::check_image(&self.images, *image)?;

        if vertices.len() < 3 || vertices.len() > Self::VERTEX_LIMIT {
            return Err(CommandError::VertexCount(vertices.len()));
        }

        if triangles.is_empty() {
            return Err(CommandError::TriangleCount);
        }

        for vertex in vertices {
            for value in [vertex.x, vertex.y, vertex.z] {
                Self::check_position(value)?;
            }
        }

        for (index, triangle) in triangles.iter().enumerate() {
            for vertex in [triangle.a, triangle.b, triangle.c] {
                if vertex as usize >= vertices.len() {
                    return Err(CommandError::VertexIndex {
                        triangle: index,
                        vertex,
                        count: vertices.len(),
                    });
                }
            }
        }

        let placement = Placement {
            x: *x,
            y: *y,
            rotation: *yaw,
            scale_x: *scale,
            scale_y: *scale,
        };

        Self::check_placement(&placement)?;
        Self::check_position(*z)?;

        for value in [pitch, roll] {
            Self::check_angle(*value)?;
        }

        let mut mesh = SceneObject::new(
            ObjectContent::Mesh {
                image: *image,
                vertices: Arc::from(vertices.as_slice()),
                triangles: Arc::from(triangles.as_slice()),
                z: *z,
                pitch: *pitch,
                roll: *roll,
            },
            placement,
            0,
        );

        mesh.light = *light;

        Ok(Some((*object, mesh)))
    }
}
