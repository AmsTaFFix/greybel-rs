use text_mesh_webgl::SdfUniforms;

use crate::texture::Texture;

pub(crate) struct SdfProgram<'a> {
    pub(crate) atlas: &'a Texture<'a>,
    pub(crate) uniforms: SdfUniforms,
    pub(crate) anisotropy: f32,
    pub(crate) screen_scale: [f32; 2],
}

pub(crate) struct Fragment {
    pub(crate) color: [f32; 4],
    pub(crate) uv: [f32; 2],
    pub(crate) uv_gradients: [[f32; 2]; 2],
}

impl SdfProgram<'_> {
    pub(crate) fn vertex_parameters(&self, scale: f32) -> [f32; 4] {
        let uniforms = &self.uniforms;
        let bold = if scale <= 0.0 { 1.0 } else { 0.0 };
        let pixel_size = [
            1.0 / (uniforms.scale[0] * self.screen_scale[0]),
            1.0 / (uniforms.scale[1] * self.screen_scale[1]),
        ];
        let mut sdf_scale = 1.0 / pixel_size[0].hypot(pixel_size[1]);

        sdf_scale *= scale.abs() * uniforms.gradient_scale * (uniforms.sharpness + 1.0);

        let mut weight =
            (uniforms.weight_normal + (uniforms.weight_bold - uniforms.weight_normal) * bold) / 4.0;

        weight = (weight + uniforms.face_dilate) * uniforms.scale_ratio_a * 0.5;

        let bias = (0.5 - weight) + (0.5 / sdf_scale);
        let alpha_clip = (1.0
            - uniforms.outline_width * uniforms.scale_ratio_a
            - uniforms.outline_softness * uniforms.scale_ratio_a)
            / 2.0
            - (0.5 / sdf_scale)
            - weight;

        [alpha_clip, sdf_scale, bias, weight]
    }

    pub(crate) fn shade(&self, fragment: &Fragment, parameters: [f32; 4]) -> Option<[f32; 4]> {
        let distance = self.distance_at_centre(fragment);

        if distance - parameters[0] < 0.0 {
            return None;
        }

        let uniforms = &self.uniforms;
        let [_, scale, bias, _] = parameters;
        let signed_distance = (bias - distance) * scale;
        let outline = uniforms.outline_width * uniforms.scale_ratio_a * scale;
        let softness = uniforms.outline_softness * uniforms.scale_ratio_a * scale;
        let mut face = uniforms.face_color;

        for (channel, color) in face.iter_mut().zip(fragment.color).take(3) {
            *channel *= color;
        }

        let face = Self::blend_face_and_outline(
            signed_distance,
            face,
            uniforms.outline_color,
            outline,
            softness,
        );

        Some(face.map(|channel| channel * fragment.color[3]))
    }

    fn blend_face_and_outline(
        distance: f32,
        mut face: [f32; 4],
        mut outline_color: [f32; 4],
        outline: f32,
        softness: f32,
    ) -> [f32; 4] {
        let face_alpha =
            1.0 - ((distance - outline * 0.5 + softness * 0.5) / (1.0 + softness)).clamp(0.0, 1.0);
        let outline_alpha = (distance + outline * 0.5).clamp(0.0, 1.0) * outline.min(1.0).sqrt();

        for channel in 0..3 {
            face[channel] *= face[3];
            outline_color[channel] *= outline_color[3];
        }

        std::array::from_fn(|channel| {
            (face[channel] + (outline_color[channel] - face[channel]) * outline_alpha) * face_alpha
        })
    }

    fn distance_at_centre(&self, fragment: &Fragment) -> f32 {
        let size = [self.atlas.width as f32, self.atlas.height as f32];
        let [along_x, along_y] = fragment.uv_gradients;
        let dx = [along_x[0] * size[0], along_x[1] * size[1]];
        let dy = [along_y[0] * size[0], along_y[1] * size[1]];
        let px = dx[0].hypot(dx[1]);
        let py = dy[0].hypot(dy[1]);
        let (major, minor) = (px.max(py), px.min(py));
        let taps = (major / minor.max(1e-6) + 0.25)
            .floor()
            .clamp(1.0, self.anisotropy.max(1.0));
        let spacing = (major / taps).min(1.0);
        let direction = if px >= py {
            dx.map(|value| value / px.max(1e-6))
        } else {
            dy.map(|value| value / py.max(1e-6))
        };
        let axis = [
            direction[0] * spacing / size[0],
            direction[1] * spacing / size[1],
        ];
        let mut sum = 0.0;
        let mut tap = 0.0;

        while tap < taps {
            let offset = tap - (taps - 1.0) * 0.5;
            let [value] = self.atlas.sample::<1>([
                fragment.uv[0] + axis[0] * offset,
                fragment.uv[1] + axis[1] * offset,
            ]);

            sum += value;
            tap += 1.0;
        }

        sum / taps
    }
}

pub(crate) struct SpriteProgram<'a> {
    pub(crate) sheet: &'a Texture<'a>,
}

impl SpriteProgram<'_> {
    pub(crate) fn shade(&self, fragment: &Fragment) -> [f32; 4] {
        let texel = self.sheet.sample::<4>(fragment.uv);

        std::array::from_fn(|channel| texel[channel] * fragment.color[channel])
    }
}
