use std::sync::Arc;

use super::SceneModel;
use crate::{
    Area, Command, CommandError, ObjectContent, Placement, Point, Rgba, SceneKind, SceneObject,
};

impl SceneModel {
    pub(super) const IDENTITY: Placement = Placement {
        x: 0.0,
        y: 0.0,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    };

    pub(super) fn apply_change(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Place { object, x, y } => {
                Self::check_position(*x)?;
                Self::check_position(*y)?;
                self.check_flat(*object)?;

                self.change_object(*object, |change| {
                    change.placement.x = *x;
                    change.placement.y = *y;
                })
            }
            Command::PlaceBatch { places } => {
                for place in places {
                    Self::check_position(place.x)?;
                    Self::check_position(place.y)?;
                    Self::check_angle(place.rotation)?;
                    self.check_flat(place.object)?;
                }

                let scene = self.find_scene()?;

                for place in places {
                    if let Some(object) = scene.objects.get_mut(&place.object) {
                        let change = Arc::make_mut(object);

                        change.placement.x = place.x;
                        change.placement.y = place.y;
                        change.placement.rotation = place.rotation;
                    }
                }

                Ok(())
            }
            Command::Rotate { object, rotation } => {
                Self::check_angle(*rotation)?;
                self.check_flat(*object)?;

                self.change_object(*object, |change| {
                    change.placement.rotation = *rotation;
                })
            }
            Command::Scale {
                object,
                scale_x,
                scale_y,
            } => {
                Self::check_scale(*scale_x)?;
                Self::check_scale(*scale_y)?;
                self.check_flat_or_billboard(*object)?;

                self.change_object(*object, |change| {
                    change.placement.scale_x = *scale_x;
                    change.placement.scale_y = *scale_y;
                })
            }
            Command::Order { object, order } => {
                self.check_flat(*object)?;

                self.change_object(*object, |change| change.order = *order)
            }
            Command::Tint { object, color } => {
                self.check_flat_or_billboard(*object)?;

                self.change_object(*object, |change| change.tint = Rgba::from_rgba(*color))
            }
            Command::Visibility { object, is_visible } => {
                self.change_object(*object, |change| change.is_visible = *is_visible)
            }
            Command::Layer { object, is_screen } => {
                self.check_flat(*object)?;

                self.change_object(*object, |change| change.is_screen = *is_screen)
            }
            Command::Scroll { object, x, y } => {
                Self::check_scroll(*x)?;
                Self::check_scroll(*y)?;
                self.check_flat(*object)?;

                self.change_object(*object, |change| change.scroll = Point { x: *x, y: *y })
            }
            Command::SetSprite {
                object,
                image,
                source,
            } => self.set_sprite(*object, *image, *source),
            Command::SetText { object, text } => self.set_text(*object, text),
            Command::SetTiles {
                object,
                area,
                tiles,
            } => self.set_tiles(*object, *area, tiles),
            Command::DestroyObject { object } => {
                let scene = self.find_scene()?;
                let removal = scene
                    .objects
                    .remove(object)
                    .ok_or(CommandError::MissingObject(*object))?;

                scene.triangle_count -= removal.triangle_count(scene.level.fade_distance);
                scene.object_memory -= removal.memory();

                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub(super) fn create_object(
        &self,
        command: &Command,
    ) -> Result<Option<(u32, SceneObject)>, CommandError> {
        let (id, content, placement, order) = match command {
            Command::Sprite {
                object,
                image,
                source,
                has_pivot,
                pivot,
                placement,
                order,
            } => {
                self.check_source(*image, *source)?;
                Self::check_point(*pivot)?;

                (
                    *object,
                    ObjectContent::Sprite {
                        image: *image,
                        source: *source,
                        pivot: *pivot,
                        has_pivot: *has_pivot,
                    },
                    placement,
                    *order,
                )
            }
            Command::Text {
                object,
                text,
                size,
                color,
                is_sharp,
                placement,
                order,
            } => {
                Self::check_text(text)?;

                if !(Self::TEXT_SIZE_MINIMUM..=Self::TEXT_SIZE_LIMIT).contains(size) {
                    return Err(CommandError::TextSize(*size));
                }

                (
                    *object,
                    ObjectContent::Text {
                        text: text.clone(),
                        size: *size,
                        color: Rgba::from_rgba(*color),
                        is_sharp: *is_sharp,
                    },
                    placement,
                    *order,
                )
            }
            Command::Tilemap {
                object,
                image,
                tile_width,
                tile_height,
                columns,
                rows,
                tiles,
                placement,
                order,
            } => {
                self.check_tilemap(
                    *image,
                    [*tile_width, *tile_height],
                    [*columns, *rows],
                    tiles,
                )?;

                (
                    *object,
                    ObjectContent::Tilemap {
                        image: *image,
                        tile_width: *tile_width,
                        tile_height: *tile_height,
                        columns: *columns,
                        rows: *rows,
                        tiles: tiles.clone(),
                    },
                    placement,
                    *order,
                )
            }
            _ => match Self::create_shape(command)? {
                Some(shape) => shape,
                None => return Ok(None),
            },
        };

        Self::check_placement(placement)?;

        Ok(Some((id, SceneObject::new(content, *placement, order))))
    }

    fn create_shape(
        command: &Command,
    ) -> Result<Option<(u32, ObjectContent, &Placement, i32)>, CommandError> {
        Ok(Some(match command {
            Command::Rectangle {
                object,
                area,
                fill,
                outline,
                outline_width,
                placement,
                order,
            } => {
                Self::check_position(area.x)?;
                Self::check_position(area.y)?;
                Self::check_extent(area.width)?;
                Self::check_extent(area.height)?;

                (
                    *object,
                    Self::create_fill(
                        ObjectContent::create_rectangle(*area),
                        *fill,
                        *outline,
                        *outline_width,
                    )?,
                    placement,
                    *order,
                )
            }
            Command::Circle {
                object,
                center,
                radius,
                fill,
                outline,
                outline_width,
                placement,
                order,
            } => {
                Self::check_point(*center)?;
                Self::check_extent(*radius)?;

                (
                    *object,
                    Self::create_fill(
                        ObjectContent::create_circle(*center, *radius),
                        *fill,
                        *outline,
                        *outline_width,
                    )?,
                    placement,
                    *order,
                )
            }
            Command::Polygon {
                object,
                points,
                fill,
                outline,
                outline_width,
                placement,
                order,
            } => {
                Self::check_polygon(points)?;

                (
                    *object,
                    Self::create_fill(points.clone(), *fill, *outline, *outline_width)?,
                    placement,
                    *order,
                )
            }
            Command::Segment {
                object,
                x0,
                y0,
                x1,
                y1,
                color,
                width,
                placement,
                order,
            } => (
                *object,
                Self::create_segment(
                    Point { x: *x0, y: *y0 },
                    Point { x: *x1, y: *y1 },
                    *color,
                    *width,
                )?,
                placement,
                *order,
            ),
            _ => return Ok(None),
        }))
    }

    fn create_segment(
        start: Point,
        end: Point,
        color: u32,
        width: f64,
    ) -> Result<ObjectContent, CommandError> {
        Self::check_point(start)?;
        Self::check_point(end)?;
        Self::check_extent(width)?;

        Ok(ObjectContent::Segment {
            start,
            end,
            color: Rgba::from_rgba(color),
            width,
        })
    }

    fn check_tilemap(
        &self,
        image: u32,
        sizes: [u32; 2],
        counts: [u32; 2],
        tiles: &[u16],
    ) -> Result<(), CommandError> {
        Self::check_image(&self.images, image)?;

        if sizes
            .iter()
            .any(|&size| size == 0 || size > Self::SIZE_LIMIT)
            || counts
                .iter()
                .any(|&count| count == 0 || count > Self::TILE_LIMIT)
        {
            return Err(CommandError::TileSize);
        }

        Self::check_tile_count(tiles, counts[0] as usize * counts[1] as usize)
    }

    fn create_fill(
        points: Vec<Point>,
        fill: u32,
        outline: u32,
        outline_width: f64,
    ) -> Result<ObjectContent, CommandError> {
        Self::check_extent(outline_width)?;

        Ok(ObjectContent::Shape {
            points,
            fill: Rgba::from_rgba(fill),
            outline: Rgba::from_rgba(outline),
            outline_width,
        })
    }

    pub(super) fn add_object(&mut self, id: u32, object: SceneObject) -> Result<(), CommandError> {
        let memory = self.memory();
        let scene = self.find_scene()?;
        let previous = scene.objects.get(&id);
        let fade = scene.level.fade_distance;
        let previous_triangles = previous.map_or(0, |previous| previous.triangle_count(fade));
        let previous_memory = previous.map_or(0, |previous| previous.memory());

        if previous.is_none() && scene.objects.len() >= Self::OBJECT_LIMIT {
            return Err(CommandError::ObjectLimit);
        }

        let triangle_count =
            (scene.triangle_count - previous_triangles).saturating_add(object.triangle_count(fade));

        if triangle_count > Self::TRIANGLE_LIMIT {
            return Err(CommandError::TriangleLimit);
        }

        if memory - previous_memory + object.memory() > Self::MEMORY_LIMIT {
            return Err(CommandError::MemoryLimit(Self::MEMORY_LIMIT));
        }

        scene.triangle_count = triangle_count;
        scene.object_memory = scene.object_memory - previous_memory + object.memory();
        scene.objects.insert(id, Arc::new(object));

        Ok(())
    }

    pub(super) fn change_object(
        &mut self,
        id: u32,
        change: impl FnOnce(&mut SceneObject),
    ) -> Result<(), CommandError> {
        let object = self
            .find_scene()?
            .objects
            .get_mut(&id)
            .ok_or(CommandError::MissingObject(id))?;

        change(Arc::make_mut(object));

        Ok(())
    }

    fn set_sprite(&mut self, id: u32, image: u32, source: Area) -> Result<(), CommandError> {
        self.check_source(image, source)?;

        let kind = match self.scene.as_ref().map(|scene| scene.kind) {
            Some(SceneKind::Level | SceneKind::Space) => "sprite or billboard",
            _ => "sprite",
        };

        self.find_content(id, kind, |content| {
            matches!(
                content,
                ObjectContent::Sprite { .. } | ObjectContent::Billboard { .. }
            )
        })?;

        self.change_object(id, |change| {
            if let ObjectContent::Sprite {
                image: current,
                source: current_source,
                ..
            }
            | ObjectContent::Billboard {
                image: current,
                source: current_source,
                ..
            } = &mut change.content
            {
                *current = image;
                *current_source = source;
            }
        })
    }

    fn set_text(&mut self, id: u32, text: &str) -> Result<(), CommandError> {
        Self::check_text(text)?;
        self.find_content(id, "text", |content| {
            matches!(content, ObjectContent::Text { .. })
        })?;

        self.change_object(id, |change| {
            if let ObjectContent::Text { text: current, .. } = &mut change.content {
                text.clone_into(current);
            }
        })
    }

    fn set_tiles(&mut self, id: u32, area: Area, tiles: &[u16]) -> Result<(), CommandError> {
        let content = self.find_content(id, "tile map", |content| {
            matches!(content, ObjectContent::Tilemap { .. })
        })?;
        let ObjectContent::Tilemap { columns, rows, .. } = *content else {
            return Ok(());
        };

        if area.x < 0
            || area.y < 0
            || i64::from(area.x) + i64::from(area.width) > i64::from(columns)
            || i64::from(area.y) + i64::from(area.height) > i64::from(rows)
        {
            return Err(CommandError::TileArea {
                object: id,
                x: area.x,
                y: area.y,
                width: area.width,
                height: area.height,
                columns,
                rows,
            });
        }

        Self::check_tile_count(tiles, area.width as usize * area.height as usize)?;

        self.change_object(id, |change| {
            if let ObjectContent::Tilemap {
                tiles: current,
                columns,
                ..
            } = &mut change.content
            {
                let columns = *columns as usize;

                for (index, &tile) in tiles.iter().enumerate() {
                    let x = area.x.unsigned_abs() as usize + index % area.width as usize;
                    let y = area.y.unsigned_abs() as usize + index / area.width as usize;

                    current[y * columns + x] = tile;
                }
            }
        })
    }

    pub(super) fn check_flat(&self, id: u32) -> Result<(), CommandError> {
        self.find_content(id, "2D object", ObjectContent::is_flat)
            .map(|_| ())
    }

    fn check_flat_or_billboard(&self, id: u32) -> Result<(), CommandError> {
        self.find_content(id, "2D object or billboard", |content| {
            content.is_flat() || matches!(content, ObjectContent::Billboard { .. })
        })
        .map(|_| ())
    }

    pub(super) fn find_content(
        &self,
        id: u32,
        kind: &'static str,
        is_kind: impl Fn(&ObjectContent) -> bool,
    ) -> Result<&ObjectContent, CommandError> {
        let object = self
            .scene
            .as_ref()
            .ok_or(CommandError::MissingScene)?
            .objects
            .get(&id)
            .ok_or(CommandError::MissingObject(id))?;

        if !is_kind(&object.content) {
            return Err(CommandError::ObjectKind { object: id, kind });
        }

        Ok(&object.content)
    }
}
