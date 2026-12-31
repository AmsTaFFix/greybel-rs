use text_mesh_core::Color;

use crate::image::RgbaImage;

pub(crate) struct SampleBuffer {
    width: u32,
    height: u32,
    layers: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Blend {
    SourceOne,
    SourceAlpha,
}

impl SampleBuffer {
    pub(crate) fn new(width: u32, height: u32, samples: usize, background: Color) -> Self {
        let pixel = [background.r, background.g, background.b, background.a];
        let layer: Vec<u8> = pixel
            .iter()
            .copied()
            .cycle()
            .take(width as usize * height as usize * 4)
            .collect();

        Self {
            width,
            height,
            layers: vec![layer; samples],
        }
    }

    pub(crate) fn from_image(image: &RgbaImage, samples: usize) -> Self {
        Self {
            width: image.width,
            height: image.height,
            layers: vec![image.rgba.clone(); samples],
        }
    }

    pub(crate) const fn width(&self) -> u32 {
        self.width
    }

    pub(crate) const fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn blend(&mut self, layer: usize, x: u32, y: u32, color: [f32; 4], blend: Blend) {
        let offset = (y as usize * self.width as usize + x as usize) * 4;
        let pixel = &mut self.layers[layer][offset..offset + 4];
        let source_factor = match blend {
            Blend::SourceOne => 1.0,
            Blend::SourceAlpha => color[3],
        };
        let destination_factor = 1.0 - color[3];

        for (channel, value) in pixel.iter_mut().zip(color) {
            let destination = f32::from(*channel) / 255.0;
            let result = value * source_factor + destination * destination_factor;

            *channel = (result.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    pub(crate) fn resolve(&self) -> RgbaImage {
        let count = self.layers.len() as f32;
        let mut rgba: Vec<u8> = (0..self.layers[0].len())
            .map(|index| {
                let sum: f32 = self
                    .layers
                    .iter()
                    .map(|layer| f32::from(layer[index]))
                    .sum();

                (sum / count).round() as u8
            })
            .collect();

        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }

        RgbaImage {
            width: self.width,
            height: self.height,
            rgba,
        }
    }
}
