use std::sync::Arc;

use greybel_scene_render::{SceneRender, TextRaster};
use greybel_terminal_extension::{Command, DockSide, RegionLayout, Rgba};

use crate::support::ReferenceScene;

#[test]
fn should_draw_the_reference_scenes_exactly() {
    for scene in ReferenceScene::create_all() {
        let frame = ReferenceScene::show(40, 24, &scene.commands);

        scene.verify(40, 24, &SceneRender::render(&frame));
    }
}

#[test]
fn should_fill_an_empty_scene_with_its_opaque_background() {
    let frame = ReferenceScene::show(3, 2, &[]);

    assert_eq!(
        SceneRender::render(&frame),
        vec![Rgba::from_rgba(0x1020_30ff); 6]
    );
}

#[test]
fn should_draw_a_frame_once_and_share_its_pixels() {
    let frame = ReferenceScene::show(2, 2, &[]);

    assert!(Arc::ptr_eq(
        &SceneRender::pixels(&frame),
        &SceneRender::pixels(&frame)
    ));
}

#[test]
fn should_draw_pixels_whose_centers_are_inside_a_shape() {
    let frame = ReferenceScene::show(
        4,
        1,
        &[Command::Rectangle {
            object: 1,
            area: ReferenceScene::create_shape_area(0.5, 0.0, 1.5, 1.0),
            fill: ReferenceScene::WHITE,
            outline: 0,
            outline_width: 0.0,
            placement: ReferenceScene::create_placement(0.0, 0.0, 0.0, 1.0, 1.0),
            order: 0,
        }],
    );
    let pixels = SceneRender::render(&frame);

    // From 0.5 to 2.0 pixels covers the centers of pixels 0 and 1.
    assert_eq!(
        pixels.iter().map(|color| color.r).collect::<Vec<_>>(),
        [0xff, 0xff, 0x10, 0x10]
    );
}

#[test]
fn should_draw_each_line_of_a_text_one_line_height_below_the_previous_one() {
    let line = TextRaster::draw("FIRST", 100, false).expect("a text coverage");
    let lines = TextRaster::draw("FIRST\nSECOND\nTHIRD", 100, false).expect("a text coverage");
    let first_rows = &lines.coverage[..(line.height * lines.width) as usize];

    assert!(
        lines.height.abs_diff(3 * line.height) <= 2,
        "{} high, a line {}",
        lines.height,
        line.height
    );

    let largest = first_rows
        .chunks(lines.width as usize)
        .zip(line.coverage.chunks(line.width as usize))
        .flat_map(|(two, one)| two.iter().zip(one).map(|(two, one)| two.abs_diff(*one)))
        .max();

    assert!(
        largest <= Some(2),
        "the first line is drawn as alone, up to rounding: {largest:?}"
    );
}

#[test]
fn should_draw_texts_in_the_terminal_font() {
    let image = TextRaster::draw("HP 100", 16, false).expect("a text coverage");
    let frame = ReferenceScene::show(
        64,
        24,
        &[Command::Text {
            object: 1,
            text: "HP 100".to_owned(),
            size: 16,
            color: ReferenceScene::WHITE,
            is_sharp: false,
            placement: ReferenceScene::create_placement(2.0, 2.0, 0.0, 1.0, 1.0),
            order: 0,
        }],
    );
    let bright_pixels: Vec<usize> = SceneRender::render(&frame)
        .iter()
        .enumerate()
        .filter(|(_, color)| color.r > 0x80)
        .map(|(index, _)| index)
        .collect();

    assert!(
        image.width > 16 && image.height >= 16,
        "{} × {}",
        image.width,
        image.height
    );
    assert!(!bright_pixels.is_empty());
    assert!(
        bright_pixels
            .iter()
            .all(|&index| index % 64 >= 2 && index / 64 >= 2)
    );
}

#[test]
fn should_compose_the_scene_at_its_scale_in_the_docked_region() {
    let mut model = greybel_terminal_extension::SceneModel::default();

    for command in [
        Command::Scene {
            kind: greybel_terminal_extension::SceneKind::Flat,
            area: greybel_terminal_extension::SceneRectangle {
                x: 1.0,
                y: 1.0,
                width: 2,
                height: 1,
            },
            scale: 2.0,
            background: 0xff00_00ff,
        },
        Command::Show,
        Command::Dock {
            side: DockSide::Top,
        },
    ] {
        model.apply(&command).expect("a scene command");
    }

    let mut rgba = [0, 0, 0, 255].repeat(6 * 60);

    SceneRender::compose(&model.region_layout(), &mut rgba, 6, 60, 1.0);

    let red: Vec<(usize, usize)> = (0..(6 * 60))
        .filter(|index| rgba[index * 4] == 255)
        .map(|index| (index % 6, index / 6))
        .collect();

    assert_eq!(
        red,
        [
            (1, 1),
            (2, 1),
            (3, 1),
            (4, 1),
            (1, 2),
            (2, 2),
            (3, 2),
            (4, 2)
        ]
    );
    SceneRender::compose(&RegionLayout::new(), &mut rgba, 6, 60, 1.0);
}

#[test]
fn should_compose_a_scene_at_a_fractional_position_on_the_pixels_whose_centers_it_covers() {
    let mut model = greybel_terminal_extension::SceneModel::default();

    for command in [
        Command::Scene {
            kind: greybel_terminal_extension::SceneKind::Flat,
            area: greybel_terminal_extension::SceneRectangle {
                x: 0.5,
                y: 1.5,
                width: 2,
                height: 1,
            },
            scale: 1.5,
            background: 0xff00_00ff,
        },
        Command::Show,
    ] {
        model.apply(&command).expect("a scene command");
    }

    let mut rgba = [0, 0, 0, 255].repeat(6 * 60);

    SceneRender::compose(&model.region_layout(), &mut rgba, 6, 60, 1.0);

    let red: Vec<(usize, usize)> = (0..(6 * 60))
        .filter(|index| rgba[index * 4] == 255)
        .map(|index| (index % 6, index / 6))
        .collect();

    assert_eq!(red, [(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)]);
}

#[test]
fn should_draw_a_sprite_following_its_image_pivot_as_one_with_that_pivot() {
    let source = ReferenceScene::create_area(0, 0, 4, 4);
    let part = ReferenceScene::create_area(2, 1, 2, 3);
    let pivot = ReferenceScene::create_point(3.5, 2.0);
    let palette = ReferenceScene::create_image_commands(1)[0].clone();
    let image_pivot_view = ReferenceScene::show(
        16,
        16,
        &[
            palette.clone(),
            ReferenceScene::create_image(1, Some(pivot)),
            ReferenceScene::create_sprite(1, 1, source, None, 8.0, 8.0),
            ReferenceScene::create_sprite(2, 1, part, None, 3.0, 12.0),
        ],
    );
    let own = ReferenceScene::show(
        16,
        16,
        &[
            palette,
            ReferenceScene::create_image(1, None),
            ReferenceScene::create_sprite(1, 1, source, Some(pivot), 8.0, 8.0),
            ReferenceScene::create_sprite(
                2,
                1,
                part,
                Some(ReferenceScene::create_point(1.5, 1.0)),
                3.0,
                12.0,
            ),
        ],
    );

    assert_eq!(
        SceneRender::render(&image_pivot_view),
        SceneRender::render(&own)
    );
}

#[test]
fn should_draw_the_screen_layer_over_the_flash_without_the_camera() {
    let frame = ReferenceScene::show(
        8,
        4,
        &[
            Command::Camera {
                x: 5.0,
                y: 2.0,
                zoom: 2.0,
            },
            create_square(1, 4.0, 1.0, ReferenceScene::WHITE),
            create_square(2, 0.0, 3.0, ReferenceScene::GREEN),
            Command::Layer {
                object: 2,
                is_screen: true,
            },
            Command::Flash { color: 0xff00_0080 },
        ],
    );
    let pixels = SceneRender::render(&frame);
    let at = |x: usize, y: usize| pixels[y * 8 + x];

    assert_eq!(at(0, 3), Rgba::from_rgba(ReferenceScene::GREEN));
    assert_eq!(
        [at(2, 0), at(3, 1)],
        [Rgba::from_rgba(0xff7f_7fff); 2],
        "the camera layer is zoomed around the view's center, then flashed"
    );
    assert_eq!(at(7, 3), Rgba::from_rgba(0x8810_18ff));
}

#[test]
fn should_move_camera_layer_objects_by_their_scroll_factors_and_zoom_them_around_the_center() {
    let frame = ReferenceScene::show(
        8,
        4,
        &[
            Command::Camera {
                x: 6.0,
                y: 2.0,
                zoom: 2.0,
            },
            create_square(1, 4.0, 2.0, ReferenceScene::RED),
            Command::Scroll {
                object: 1,
                x: 0.0,
                y: 0.0,
            },
            create_square(2, 4.0, 1.0, ReferenceScene::BLUE),
            Command::Scroll {
                object: 2,
                x: 0.5,
                y: 0.5,
            },
        ],
    );
    let pixels = SceneRender::render(&frame);
    let colors: Vec<u32> = pixels.iter().map(|color| color.to_rgba()).collect();
    let find = |color: u32| -> Vec<usize> {
        (0..colors.len())
            .filter(|&index| colors[index] == color)
            .collect()
    };

    assert_eq!(find(ReferenceScene::RED), [20, 21, 28, 29]);
    assert_eq!(find(ReferenceScene::BLUE), [2, 3, 10, 11]);
}

#[test]
fn should_draw_each_pixel_of_a_sharp_text_in_full_or_not_at_all() {
    let draw = |is_sharp: bool| {
        let frame = ReferenceScene::show(
            48,
            16,
            &[Command::Text {
                object: 1,
                text: "TIME 1:23".to_owned(),
                size: 12,
                color: ReferenceScene::WHITE,
                is_sharp,
                placement: ReferenceScene::create_placement(1.0, 1.0, 0.0, 1.0, 1.0),
                order: 0,
            }],
        );

        SceneRender::render(&frame)
    };
    let background = Rgba::from_rgba(0x1020_30ff);
    let white = Rgba::from_rgba(ReferenceScene::WHITE);
    let sharp = draw(true);
    let smooth = draw(false);

    assert!(sharp.contains(&white));
    assert!(
        sharp
            .iter()
            .all(|&color| color == background || color == white)
    );
    assert!(
        smooth
            .iter()
            .any(|&color| color != background && color != white)
    );
}

/// A stroke is omitted when a row or column that the smoothed text covers by 30% or more has no sharp pixel within one
/// pixel. The font is monospaced, so preceding spaces move a glyph across the pixel columns.
#[test]
fn should_keep_every_stroke_of_a_sharp_text_from_18_scene_pixels() {
    const WIDTH: usize = 160;
    const HEIGHT: usize = 32;

    let draw = |text: &str, size: u32, is_sharp: bool| {
        let frame = ReferenceScene::show(
            u32::try_from(WIDTH).expect("a small scene"),
            u32::try_from(HEIGHT).expect("a small scene"),
            &[Command::Text {
                object: 1,
                text: text.to_owned(),
                size,
                color: ReferenceScene::WHITE,
                is_sharp,
                placement: ReferenceScene::create_placement(2.0, 2.0, 0.0, 1.0, 1.0),
                order: 0,
            }],
        );

        SceneRender::render(&frame)
    };
    let find_lost_strokes = |size: u32, glyphs: &str| -> Vec<String> {
        let mut lost = Vec::new();

        for position in 0..10 {
            for glyph in glyphs.chars() {
                let text = format!("{}{glyph}", " ".repeat(position));
                let sharp = draw(&text, size, true);
                let smooth = draw(&text, size, false);
                let coverage = |x: usize, y: usize| {
                    f64::from(smooth[y * WIDTH + x].r - 0x10) / f64::from(0xff - 0x10)
                };
                let is_drawn = |x: usize, y: usize| sharp[y * WIDTH + x].r == 0xff;
                let is_row_lost = |y: usize| {
                    (0..WIDTH).any(|x| coverage(x, y) >= 0.3)
                        && !(y.saturating_sub(1)..=(y + 1).min(HEIGHT - 1))
                            .any(|row| (0..WIDTH).any(|x| is_drawn(x, row)))
                };
                let is_column_lost = |x: usize| {
                    (0..HEIGHT).any(|y| coverage(x, y) >= 0.3)
                        && !(x.saturating_sub(1)..=(x + 1).min(WIDTH - 1))
                            .any(|column| (0..HEIGHT).any(|y| is_drawn(column, y)))
                };

                if (0..HEIGHT).any(is_row_lost) || (0..WIDTH).any(is_column_lost) {
                    lost.push(format!("{glyph} after {position} spaces"));
                }
            }
        }

        lost
    };

    assert!(find_lost_strokes(12, "=").contains(&"= after 0 spaces".to_owned()));
    assert!(!find_lost_strokes(14, "+").is_empty());
    assert!(!find_lost_strokes(16, "!*").is_empty());

    for size in [18, 20, 24] {
        assert_eq!(
            find_lost_strokes(
                size,
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-=*/\\|!?:;.,'\"#$%&()[]{}<>^~_@"
            ),
            Vec::<String>::new(),
            "size {size}"
        );
    }
}

fn create_square(object: u32, x: f64, y: f64, fill: u32) -> Command {
    Command::Rectangle {
        object,
        area: ReferenceScene::create_shape_area(x, y, 1.0, 1.0),
        fill,
        outline: 0,
        outline_width: 0.0,
        placement: ReferenceScene::create_placement(0.0, 0.0, 0.0, 1.0, 1.0),
        order: 0,
    }
}
