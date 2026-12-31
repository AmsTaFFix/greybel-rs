use text_mesh_core::Color;
use text_mesh_raster::RgbaImage;

use crate::support::{create_solid_quads, create_sprite_quads, draw, draw_over, pixel};

#[test]
fn should_clear_to_the_background() {
    let image = draw(3.0, 2.0, 2, &[]);

    assert_eq!(
        (image.width, image.height, pixel(&image, 2, 1)),
        (3, 2, [0, 0, 0, 255])
    );
}

#[test]
fn should_sample_the_sheet_with_v_from_the_bottom_row_up() {
    let white = Color::new(255, 255, 255, 255);
    let image = draw(
        2.0,
        2.0,
        1,
        &[create_sprite_quads(&[[0.0, 0.0, 2.0, 2.0]], white)],
    );

    let corners = [
        pixel(&image, 0, 0),
        pixel(&image, 1, 0),
        pixel(&image, 0, 1),
        pixel(&image, 1, 1),
    ];

    assert_eq!(
        corners,
        [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 255, 255]
        ]
    );
}

#[test]
fn should_draw_a_shared_edge_once() {
    let half_white = Color::new(255, 255, 255, 128);
    let image = draw(
        8.0,
        8.0,
        1,
        &[create_solid_quads(&[[0.0, 0.0, 8.0, 8.0]], half_white)],
    );

    let shades: std::collections::BTreeSet<[u8; 4]> =
        image.rgba.as_chunks::<4>().0.iter().copied().collect();

    assert_eq!(
        shades.into_iter().collect::<Vec<_>>(),
        [[128, 128, 128, 255]]
    );
}

#[test]
fn should_average_the_samples_of_an_edge_pixel() {
    let white = Color::new(255, 255, 255, 255);

    let image = draw(
        2.0,
        1.0,
        2,
        &[create_solid_quads(&[[0.0, 0.0, 1.5, 1.0]], white)],
    );

    assert_eq!(
        (pixel(&image, 0, 0), pixel(&image, 1, 0)),
        ([255, 255, 255, 255], [128, 128, 128, 255])
    );
}

#[test]
fn should_blend_over_the_given_image() {
    let half_white = Color::new(255, 255, 255, 128);
    let red = RgbaImage {
        width: 2,
        height: 1,
        rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
    };

    let image = draw_over(
        &red,
        1,
        &[create_solid_quads(&[[0.0, 0.0, 1.0, 1.0]], half_white)],
    );

    assert_eq!(
        (pixel(&image, 0, 0), pixel(&image, 1, 0)),
        ([255, 128, 128, 255], [0, 0, 255, 255])
    );
}
