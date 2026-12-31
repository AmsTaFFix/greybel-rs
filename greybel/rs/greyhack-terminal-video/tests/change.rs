use greybel_terminal_extension::{Command, RegionLayout, SceneKind, SceneModel, SceneRectangle};
use greyhack_terminal_video::{Frame, FrameChange};

use crate::support::comparison::create_image;

#[test]
fn should_count_changed_pixels_and_their_rows() {
    let previous = create_image(4, 3, [10, 10, 10, 255]);
    let mut next = previous.clone();

    next.rgba[4..8].copy_from_slice(&[200, 10, 10, 255]);
    next.rgba[(4 * 4 * 2)..(4 * 4 * 2 + 4)].copy_from_slice(&[11, 12, 10, 255]);
    next.rgba[(4 * 4 * 2 + 4)..(4 * 4 * 2 + 8)].copy_from_slice(&[10, 10, 90, 255]);

    let change = FrameChange::measure(&previous, &next).expect("same size");

    assert_eq!(change.pixel_count, 2);
    assert_eq!(change.total_count, 12);
    assert_eq!(change.rows, Some((0, 2)));
    assert!(FrameChange::measure(&previous, &create_image(2, 2, [0, 0, 0, 255])).is_none());
    assert_eq!(
        FrameChange::measure(&previous, &previous).map(|change| change.rows),
        Some(None)
    );
}

#[test]
fn should_mark_a_change_of_the_same_text_and_scene_frame_as_flicker() {
    let mut model = SceneModel::default();

    model
        .apply(&Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 4,
                height: 4,
            },
            scale: 1.0,
            background: 255,
        })
        .expect("a scene");
    model.apply(&Command::Show).expect("a show");

    let initial_layout = model.region_layout();

    model
        .apply(&Command::Camera {
            x: 1.0,
            y: 1.0,
            zoom: 1.0,
        })
        .expect("a camera");
    model.apply(&Command::Show).expect("a show");

    let camera_layout = model.region_layout();
    let previous = create_image(4, 3, [10, 10, 10, 255]);
    let mut next = previous.clone();

    next.rgba[0..4].copy_from_slice(&[200, 10, 10, 255]);

    let change = FrameChange::measure(&previous, &next).expect("same size");
    let create_frame = |text: &str, region_layout: &RegionLayout, image: Option<_>| Frame {
        rich_lines: vec![text.to_owned()],
        region_layout: region_layout.clone(),
        image,
        ..Frame::default()
    };
    let first = create_frame("score 1", &initial_layout, Some(previous.clone()));

    assert!(change.is_flicker(
        &first,
        &create_frame("score 1", &initial_layout, Some(next.clone()))
    ));
    assert!(!change.is_flicker(
        &first,
        &create_frame("score 1", &camera_layout, Some(next.clone()))
    ));
    assert!(!change.is_flicker(
        &first,
        &create_frame("score 2", &initial_layout, Some(next.clone()))
    ));
    assert!(!change.is_flicker(&first, &create_frame("score 1", &initial_layout, None)));
    assert!(
        !FrameChange::measure(&previous, &previous)
            .expect("same size")
            .is_flicker(&first, &first)
    );
}
