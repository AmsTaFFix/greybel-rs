use text_mesh_font::{FaceInfo, FontAsset};
use text_mesh_test_support::fonts::create_font;

pub fn create_primary_font() -> FontAsset {
    FontAsset {
        face: FaceInfo {
            point_size: 40.0,
            scale: 1.0,
            line_height: 50.0,
            ..FaceInfo::default()
        },
        ..create_font("Primary SDF", "ab ", 20.0, &[])
    }
}
