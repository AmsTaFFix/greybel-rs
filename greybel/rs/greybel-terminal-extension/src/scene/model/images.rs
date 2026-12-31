use std::collections::BTreeMap;
use std::sync::Arc;

use super::SceneModel;
use crate::scene::image::{ImageUpload, PixelIndexStorage, SceneImage, ShadedPalette};
use crate::{Area, Command, CommandError, Point, Rgba};

impl SceneModel {
    pub(super) fn apply_image(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Palette { first, colors } => self.set_palette(*first, colors),
            Command::Image {
                image,
                width,
                height,
                has_pivot,
                pivot,
                pixels,
            } => {
                if *has_pivot {
                    Self::check_point(*pivot)?;
                }

                self.upload_image(&ImageUpload {
                    id: *image,
                    width: *width,
                    height: *height,
                    pivot: has_pivot.then_some(*pivot),
                    pixels,
                    is_wide: false,
                    shades: &[],
                    blends: &[],
                })
            }
            Command::ShadedImage {
                image,
                width,
                height,
                has_pivot,
                pivot,
                is_wide,
                pixels,
                shades,
                blends,
            } => {
                if *has_pivot {
                    Self::check_point(*pivot)?;
                }

                self.upload_image(&ImageUpload {
                    id: *image,
                    width: *width,
                    height: *height,
                    pivot: has_pivot.then_some(*pivot),
                    pixels,
                    is_wide: *is_wide,
                    shades,
                    blends,
                })
            }
            Command::Pivot { image, x, y } => {
                let pivot = Point { x: *x, y: *y };

                Self::check_point(pivot)?;
                Self::find_image(&mut self.images, *image)?.set_pivot(pivot);

                Ok(())
            }
            Command::Frame { image, pixels } => {
                let target = Self::check_image(&self.images, *image)?;

                Self::check_pixel_count(
                    pixels,
                    target.width() as usize * target.height() as usize,
                )?;
                self.prepare_image(*image, PixelIndexStorage::needs_wide(pixels), false)?
                    .replace_pixels(pixels);

                Ok(())
            }
            Command::Patch {
                image,
                area,
                pixels,
            } => {
                Self::check_pixel_count(pixels, area.width as usize * area.height as usize)?;
                self.prepare_image(*image, PixelIndexStorage::needs_wide(pixels), false)?
                    .patch(*area, pixels);

                Ok(())
            }
            Command::Fill { image, area, color } => {
                self.prepare_image(*image, PixelIndexStorage::is_wide_index(*color), false)?
                    .fill(*area, *color);

                Ok(())
            }
            Command::Blit { .. } | Command::ColumnBatch { .. } | Command::SpanBatch { .. } => {
                self.apply_copy(command)
            }
            Command::LineBatch { image, lines } => {
                let is_wide = lines
                    .iter()
                    .any(|line| PixelIndexStorage::is_wide_index(line.color));

                self.prepare_image(*image, is_wide, false)?
                    .draw_lines(lines);

                Ok(())
            }
            Command::DestroyImage { image } => self.destroy_image(*image),
            _ => Ok(()),
        }
    }

    fn apply_copy(&mut self, command: &Command) -> Result<(), CommandError> {
        match command {
            Command::Blit {
                image,
                source,
                area,
                source_area,
                shade,
            } => self.draw(
                *image,
                *source,
                *shade < u8::MAX,
                |target, source, palette| {
                    target.blit(source, *area, *source_area, *shade, palette);
                },
            ),
            Command::ColumnBatch {
                image,
                source,
                columns,
            } => self.draw(
                *image,
                *source,
                columns.iter().any(|column| column.shade < u8::MAX),
                |target, source, palette| {
                    target.draw_columns(source, columns, palette);
                },
            ),
            Command::SpanBatch {
                image,
                source,
                spans,
            } => self.draw(
                *image,
                *source,
                spans.iter().any(|span| span.shade < u8::MAX),
                |target, source, palette| {
                    target.draw_spans(source, spans, palette);
                },
            ),
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn image(&self, id: u32) -> Option<&SceneImage> {
        self.images.get(&id)
    }

    pub fn image_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.images.keys().copied()
    }

    pub fn resolve_image(&mut self, id: u32) -> Option<Arc<[Rgba]>> {
        let palette = &self.palette;

        self.images.get_mut(&id).map(|image| image.resolve(palette))
    }

    fn set_palette(&mut self, first: u32, colors: &[u32]) -> Result<(), CommandError> {
        let first = first as usize;
        let end = first.saturating_add(colors.len());

        if end > Self::PALETTE_LIMIT {
            return Err(CommandError::PaletteLimit(end));
        }

        let mut palette = self.palette.colors().to_vec();

        if palette.len() < end {
            palette.resize(end, Rgba::TRANSPARENT);
        }

        for (entry, &color) in palette[first..end].iter_mut().zip(colors) {
            *entry = Rgba::from_rgba(color);
        }

        self.palette = ShadedPalette::new(palette);

        for image in self.images.values_mut() {
            image.clear_colors();
        }

        Ok(())
    }

    fn upload_image(&mut self, upload: &ImageUpload<'_>) -> Result<(), CommandError> {
        let ImageUpload {
            id, width, height, ..
        } = *upload;

        Self::check_size(width, height)?;

        if let Some(previous) = self.images.get(&id)
            && (previous.width() != width || previous.height() != height)
            && let Some(object) = self.find_user(id)
        {
            return Err(CommandError::ImageReplacement {
                image: id,
                object,
                width: previous.width(),
                height: previous.height(),
            });
        }

        let previous = self.images.get(&id).map_or(0, SceneImage::memory);
        let count = width as usize * height as usize;

        self.check_memory(SceneImage::compute_upload_memory(upload), previous)?;
        Self::check_pixel_count(upload.pixels, count)?;
        upload.check_additions(count)?;
        self.images.insert(id, SceneImage::create(upload));

        Ok(())
    }

    fn destroy_image(&mut self, id: u32) -> Result<(), CommandError> {
        if !self.images.contains_key(&id) {
            return Err(CommandError::MissingImage(id));
        }

        if let Some(object) = self.find_user(id) {
            return Err(CommandError::ImageUse { image: id, object });
        }

        self.images.remove(&id);

        Ok(())
    }

    fn find_user(&self, image: u32) -> Option<u32> {
        self.objects()
            .find(|(_, object)| object.image() == Some(image))
            .map(|(id, _)| id)
    }

    fn prepare_image(
        &mut self,
        id: u32,
        is_wide: bool,
        is_shaded: bool,
    ) -> Result<&mut SceneImage, CommandError> {
        let growth = Self::check_image(&self.images, id)?.compute_growth(is_wide, is_shaded);

        self.check_memory(growth, 0)?;

        let image = Self::find_image(&mut self.images, id)?;

        image.prepare(is_wide, is_shaded);

        Ok(image)
    }

    fn draw(
        &mut self,
        target: u32,
        source: u32,
        is_shaded: bool,
        draw: impl FnOnce(&mut SceneImage, &SceneImage, &ShadedPalette),
    ) -> Result<(), CommandError> {
        let source_image = Self::check_image(&self.images, source)?;
        let is_wide = source_image.is_wide();
        let is_shaded = is_shaded || source_image.has_shades();

        self.prepare_image(target, is_wide, is_shaded)?;

        let mut target_image = self
            .images
            .remove(&target)
            .ok_or(CommandError::MissingImage(target))?;

        match self.images.get(&source) {
            Some(source_image) => draw(&mut target_image, source_image, &self.palette),
            None => {
                let copy = target_image.clone();

                draw(&mut target_image, &copy, &self.palette);
            }
        }

        self.images.insert(target, target_image);

        Ok(())
    }

    const fn check_pixel_count(pixels: &[u16], count: usize) -> Result<(), CommandError> {
        if pixels.len() != count {
            return Err(CommandError::PixelCount {
                target: count,
                actual: pixels.len(),
            });
        }

        Ok(())
    }

    fn find_image(
        images: &mut BTreeMap<u32, SceneImage>,
        id: u32,
    ) -> Result<&mut SceneImage, CommandError> {
        images.get_mut(&id).ok_or(CommandError::MissingImage(id))
    }

    pub(super) fn check_image(
        images: &BTreeMap<u32, SceneImage>,
        id: u32,
    ) -> Result<&SceneImage, CommandError> {
        images.get(&id).ok_or(CommandError::MissingImage(id))
    }

    pub(super) fn check_source(&self, image: u32, source: Area) -> Result<(), CommandError> {
        let source_image = Self::check_image(&self.images, image)?;

        if source.x < 0
            || source.y < 0
            || source.width == 0
            || source.height == 0
            || i64::from(source.x) + i64::from(source.width) > i64::from(source_image.width())
            || i64::from(source.y) + i64::from(source.height) > i64::from(source_image.height())
        {
            return Err(CommandError::SourceArea {
                image,
                x: source.x,
                y: source.y,
                width: source.width,
                height: source.height,
                image_width: source_image.width(),
                image_height: source_image.height(),
            });
        }

        Ok(())
    }
}
