use text_mesh_raster::{ImageRegion, ImageTransform, RgbaImage};

#[test]
fn should_crop_and_scale_with_nearest_neighbour_pixels() {
    let image = RgbaImage {
        width: 2,
        height: 2,
        rgba: vec![1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255, 4, 0, 0, 255],
    };
    let transform = ImageTransform::new(
        Some(ImageRegion {
            x: 1,
            y: 0,
            width: 1,
            height: 2,
        }),
        2.0,
    );

    let result = transform.apply(&image);

    assert_eq!((result.width, result.height), (2, 4));
    assert_eq!(
        result.rgba.iter().step_by(4).copied().collect::<Vec<_>>(),
        [2, 2, 2, 2, 4, 4, 4, 4]
    );
}

#[test]
fn should_average_the_pixels_a_reduced_pixel_covers() {
    let image = RgbaImage {
        width: 2,
        height: 2,
        rgba: vec![0, 0, 0, 255, 100, 0, 0, 255, 200, 0, 0, 255, 100, 0, 0, 255],
    };

    let result = ImageTransform::new(None, 0.5).apply(&image);

    assert_eq!((result.width, result.height), (1, 1));
    assert_eq!(result.rgba, [100, 0, 0, 255]);
}

#[test]
fn should_decode_its_png() {
    let image = RgbaImage {
        width: 1,
        height: 1,
        rgba: vec![1, 2, 3, 4],
    };

    assert_eq!(
        RgbaImage::decode_png(&image.encode_png()).expect("PNG decodes"),
        image
    );
}
