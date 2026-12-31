use std::borrow::Cow;

use text_mesh_font::{FontAsset, FontSet, SdfMaterial};

pub fn create_material(gradient_scale: f32) -> SdfMaterial {
    SdfMaterial {
        gradient_scale,
        weight_bold: 0.75,
        ..SdfMaterial::default()
    }
}

pub fn create_font_set() -> FontSet {
    let create_font = |name: &'static str, gradient_scale: f32| FontAsset {
        name: Cow::Borrowed(name),
        material: Some(create_material(gradient_scale)),
        ..FontAsset::default()
    };

    text_mesh_test_support::fonts::create_font_set(
        vec![
            create_font("Primary SDF", 6.0),
            create_font("Fallback SDF", 10.0),
        ],
        &[],
    )
}
