use greybel_scene_render::{SceneRender, TerminalTextureTable};
use greybel_terminal_extension::RegionLayout;
use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME};
use text_mesh_raster::{RasterFrame, Rasterizer, RgbaImage};
use text_mesh_webgl::Projection;

use crate::view::TerminalView;

pub struct TerminalImage;

impl TerminalImage {
    #[must_use]
    pub fn draw(view: &TerminalView, pixel_ratio: f32) -> RgbaImage {
        let frame = RasterFrame {
            projection: Projection {
                width: view.width(),
                height: view.window_height(),
                pixel_ratio,
            },
            sample_count: TerminalView::SAMPLE_COUNT,
            anisotropy: TerminalView::ANISOTROPY,
            background: TERMINAL_THEME.background,
        };

        Rasterizer::new(&TERMINAL_TEXT.font_set, TerminalTextureTable::table())
            .draw(&frame, &view.meshes())
    }

    #[must_use]
    pub fn draw_with_scene(
        view: &TerminalView,
        pixel_ratio: f32,
        scene: &RegionLayout,
    ) -> RgbaImage {
        let mut view = view.clone();
        let region = scene.region_for(view.width(), view.window_height());

        view.resize_region(view.width(), view.window_height(), &region);

        let mut image = Self::draw(&view, pixel_ratio);

        SceneRender::compose(
            scene,
            &mut image.rgba,
            image.width,
            image.height,
            pixel_ratio,
        );

        image
    }
}
