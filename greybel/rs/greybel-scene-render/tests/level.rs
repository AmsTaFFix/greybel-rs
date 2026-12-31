use greybel_scene_render::{LevelView, SceneRender};
use greybel_terminal_extension::{Command, Rgba, SceneKind};

use crate::support::ReferenceScene;

#[test]
fn should_draw_the_level_reference_scenes_exactly() {
    for scene in ReferenceScene::create_all_levels() {
        let frame = ReferenceScene::show_level(&scene.commands);

        scene.verify(
            ReferenceScene::LEVEL_WIDTH,
            ReferenceScene::LEVEL_HEIGHT,
            &SceneRender::render(&frame),
        );
    }
}

#[test]
fn should_show_the_background_color_without_objects() {
    let pixels = SceneRender::render(&ReferenceScene::show_level(&[]));

    assert!(
        pixels
            .iter()
            .all(|&color| color == Rgba::from_rgba(0x1020_30ff))
    );
}

#[test]
fn should_hide_a_billboard_behind_a_nearer_wall() {
    let wall = ReferenceScene::create_wall(1, [64.0, -32.0, 64.0, 32.0], [0.0, 64.0], 255);
    let billboard = ReferenceScene::create_billboard(2, 96.0, 0.0, 16.0, 255);
    let center = (ReferenceScene::LEVEL_HEIGHT / 2 * ReferenceScene::LEVEL_WIDTH
        + ReferenceScene::LEVEL_WIDTH / 2) as usize;
    let alone = SceneRender::render(&ReferenceScene::show_level(std::slice::from_ref(
        &billboard,
    )));
    let wall_view = SceneRender::render(&ReferenceScene::show_level(std::slice::from_ref(&wall)));
    let both = SceneRender::render(&ReferenceScene::show_level(&[wall, billboard]));

    assert_ne!(alone[center], wall_view[center]);
    assert_eq!(both, wall_view);
}

#[test]
fn should_draw_the_nearer_of_two_walls() {
    let near = ReferenceScene::create_wall(1, [64.0, -32.0, 64.0, 32.0], [0.0, 64.0], 255);
    let far = ReferenceScene::create_wall(2, [128.0, -64.0, 128.0, 64.0], [0.0, 64.0], 100);

    assert_eq!(
        SceneRender::render(&ReferenceScene::show_level(&[far.clone(), near.clone()])),
        SceneRender::render(&ReferenceScene::show_level(&[near, far])),
    );
}

#[test]
fn should_darken_a_wall_with_its_depth_under_a_fade() {
    let wall = ReferenceScene::create_wall(1, [32.0, -8.0, 400.0, -8.0], [0.0, 64.0], 255);
    let brightness = |commands: &[Command]| -> Vec<u32> {
        SceneRender::render(&ReferenceScene::show_level(commands))
            .iter()
            .map(|color| u32::from(color.r) + u32::from(color.g) + u32::from(color.b))
            .collect()
    };
    let background = brightness(&[]);
    let light_view = brightness(std::slice::from_ref(&wall));
    let fade_view = brightness(&[
        wall,
        Command::Fade {
            distance: 128.0,
            level: 0,
        },
    ]);
    let wall_sum = |pixels: &[u32]| -> u32 {
        pixels
            .iter()
            .zip(&light_view)
            .zip(&background)
            .filter(|((_, light_view), background)| light_view != background)
            .map(|((pixel, _), _)| pixel)
            .sum()
    };

    assert!(wall_sum(&fade_view) < wall_sum(&light_view) * 3 / 4);
}

#[test]
fn should_clip_a_wall_that_passes_through_the_camera() {
    let wall = ReferenceScene::create_wall(1, [-64.0, 16.0, 256.0, 16.0], [0.0, 64.0], 255);
    let pixels = SceneRender::render(&ReferenceScene::show_level(&[wall]));

    assert!(
        pixels
            .iter()
            .any(|&color| color != Rgba::from_rgba(0x1020_30ff))
    );
}

#[test]
fn should_move_the_picture_by_the_shift_without_changing_it() {
    const HEIGHT: u32 = 120;
    const SHIFT: u32 = 40;

    let width = ReferenceScene::LEVEL_WIDTH as usize;
    let render = |shift: f64| {
        let mut commands = ReferenceScene::create_shift_view();

        commands.pop();
        commands.push(ReferenceScene::create_shift_camera(
            [0.0, 0.0, 32.0, 0.0, 8.0],
            shift,
        ));

        SceneRender::render(&ReferenceScene::show_sized_world(
            SceneKind::Level,
            HEIGHT,
            &commands,
        ))
    };
    let rows = |pixels: &[Rgba], first: u32| {
        pixels[first as usize * width..(first + HEIGHT - SHIFT) as usize * width].to_vec()
    };
    let level = render(0.0);
    let down = render(f64::from(SHIFT));
    let up = render(-f64::from(SHIFT));

    assert_ne!(level, down);
    assert_eq!(rows(&down, SHIFT), rows(&level, 0));
    assert_eq!(rows(&up, 0), rows(&level, SHIFT));
}

#[test]
fn should_blend_the_flash_over_every_pixel() {
    let pixels = SceneRender::render(&ReferenceScene::show_level(&[Command::Flash {
        color: 0xff00_0080,
    }]));

    assert!(
        pixels
            .iter()
            .all(|&color| color == Rgba::from_rgba(0x8810_18ff))
    );
}

#[test]
fn should_light_a_wall_as_a_shade_darkens_an_image() {
    let center = (ReferenceScene::LEVEL_HEIGHT / 2 * ReferenceScene::LEVEL_WIDTH
        + ReferenceScene::LEVEL_WIDTH / 2) as usize;
    let draw = |light: u8| {
        SceneRender::render(&ReferenceScene::show_level(&[ReferenceScene::create_wall(
            1,
            [64.0, -64.0, 64.0, 64.0],
            [0.0, 64.0],
            light,
        )]))
    };

    for light in [0, 1, 100, 254] {
        assert_eq!(
            draw(light)[center],
            draw(255)[center].darken(light),
            "{light}"
        );
    }
}

#[test]
fn should_compute_the_light_of_the_fade() {
    let frame = ReferenceScene::show_level(&[Command::Fade {
        distance: 100.0,
        level: 51,
    }]);
    let view = LevelView::new(&frame);

    assert_eq!(view.find_shade(255, 0.0), 0);
    assert_eq!(view.find_shade(255, 50.0), 102);
    assert_eq!(view.find_shade(255, 400.0), 204);
    assert_eq!(view.find_shade(0, 0.0), 255);
}

#[test]
fn should_draw_the_screen_layer_over_the_flash_in_scene_pixels() {
    let bar = Command::Rectangle {
        object: 20,
        area: ReferenceScene::create_shape_area(0.0, 30.0, 64.0, 10.0),
        fill: 0x4040_40ff,
        outline: 0,
        outline_width: 0.0,
        placement: ReferenceScene::create_placement(0.0, 0.0, 0.0, 1.0, 1.0),
        order: 0,
    };
    let flash = Command::Flash { color: 0xff00_0080 };
    let row = |pixels: &[Rgba], y: u32| -> Vec<Rgba> {
        let start = (y * ReferenceScene::LEVEL_WIDTH) as usize;

        pixels[start..start + ReferenceScene::LEVEL_WIDTH as usize].to_vec()
    };
    let flash_view = SceneRender::render(&ReferenceScene::show_level(&[
        ReferenceScene::create_wall(1, [64.0, -32.0, 64.0, 32.0], [0.0, 64.0], 255),
        flash.clone(),
        bar.clone(),
    ]));
    let camera_view = SceneRender::render(&ReferenceScene::show_level(&[
        ReferenceScene::create_level_camera(40.0, 12.0, 20.0, 135.0),
        flash,
        bar,
    ]));

    assert!(
        row(&flash_view, 35)
            .iter()
            .all(|&color| color == Rgba::from_rgba(0x4040_40ff))
    );
    assert_eq!(row(&flash_view, 35), row(&camera_view, 35));
    assert_ne!(row(&flash_view, 20), row(&camera_view, 20));
}

#[test]
fn should_draw_a_billboard_following_its_image_pivot_as_one_with_that_pivot() {
    let billboard = |has_pivot: bool| Command::Billboard {
        object: 2,
        image: 3,
        source: ReferenceScene::create_area(0, 0, 4, 8),
        has_pivot,
        pivot: ReferenceScene::create_point(2.0, 8.0),
        x: 96.0,
        y: 0.0,
        z: 16.0,
        scale_x: 4.0,
        scale_y: 4.0,
        light: 255,
    };
    let pivot = Command::Pivot {
        image: 3,
        x: 2.0,
        y: 8.0,
    };
    let lower = Command::Pivot {
        image: 3,
        x: 2.0,
        y: 2.0,
    };
    let own = SceneRender::render(&ReferenceScene::show_level(&[billboard(true)]));

    assert_eq!(
        SceneRender::render(&ReferenceScene::show_level(&[
            billboard(false),
            pivot.clone()
        ])),
        own
    );
    assert_eq!(
        SceneRender::render(&ReferenceScene::show_level(&[
            billboard(true),
            lower.clone()
        ])),
        own,
        "a pivot of its own"
    );
    assert_ne!(
        SceneRender::render(&ReferenceScene::show_level(&[billboard(false), lower])),
        own
    );
}
