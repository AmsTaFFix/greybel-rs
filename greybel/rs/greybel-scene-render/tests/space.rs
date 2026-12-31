use greybel_scene_render::SceneRender;
use greybel_terminal_extension::{Command, Rgba};

use crate::support::ReferenceScene;

const BACKGROUND: u32 = 0x1020_30ff;

#[test]
fn should_draw_the_space_reference_scenes_exactly() {
    for scene in ReferenceScene::create_all_spaces() {
        let frame = ReferenceScene::show_space(&scene.commands);

        scene.verify(
            ReferenceScene::LEVEL_WIDTH,
            ReferenceScene::LEVEL_HEIGHT,
            &SceneRender::render(&frame),
        );
    }
}

#[test]
fn should_hide_a_mesh_behind_a_nearer_wall() {
    let wall = ReferenceScene::create_wall(1, [64.0, -32.0, 64.0, 32.0], [0.0, 64.0], 255);
    let cube = ReferenceScene::create_cube(2, [112.0, 0.0, 32.0], [30.0, 20.0, 0.0], 32.0, 255);
    let alone = SceneRender::render(&ReferenceScene::show_space(std::slice::from_ref(&cube)));
    let wall_view = SceneRender::render(&ReferenceScene::show_space(std::slice::from_ref(&wall)));
    let both = SceneRender::render(&ReferenceScene::show_space(&[cube, wall]));

    assert!(
        alone
            .iter()
            .any(|&color| color != Rgba::from_rgba(BACKGROUND))
    );
    assert_eq!(both, wall_view);
}

#[test]
fn should_light_a_mesh_as_a_wall() {
    let center = (ReferenceScene::LEVEL_HEIGHT / 2 * ReferenceScene::LEVEL_WIDTH
        + ReferenceScene::LEVEL_WIDTH / 2) as usize;
    let draw = |light: u8| {
        SceneRender::render(&ReferenceScene::show_space(&[ReferenceScene::create_cube(
            1,
            [64.0, 0.0, 32.0],
            [0.0, 0.0, 0.0],
            32.0,
            light,
        )]))
    };

    for light in [0, 77, 200] {
        assert_eq!(
            draw(light)[center],
            draw(255)[center].darken(light),
            "{light}"
        );
    }
}

#[test]
fn should_move_the_background_down_as_the_camera_looks_up() {
    let sky = Command::Background {
        object: 1,
        image: 4,
        turn_width: 64,
        top: 0.0,
    };
    let rows = |pitch: f64| -> usize {
        let pixels = SceneRender::render(&ReferenceScene::show_space(&[
            sky.clone(),
            ReferenceScene::create_pitch_camera(0.0, 0.0, 32.0, 0.0, pitch),
        ]));

        pixels
            .chunks(ReferenceScene::LEVEL_WIDTH as usize)
            .position(|row| row[0] != Rgba::from_rgba(BACKGROUND))
            .expect("a sky row")
    };

    assert_eq!(rows(0.0), 0);
    assert_eq!(rows(10.0), 6);
}

#[test]
fn should_fail_a_mesh_in_a_level_and_a_level_command_in_a_flat_scene() {
    let mut model = greybel_terminal_extension::SceneModel::default();

    for command in ReferenceScene::create_level_images() {
        model.apply(&command).expect("an image");
    }

    model
        .apply(&Command::Scene {
            kind: greybel_terminal_extension::SceneKind::Level,
            area: ReferenceScene::create_scene_rectangle(8, 8),
            scale: 1.0,
            background: BACKGROUND,
        })
        .expect("a level");

    assert_eq!(
        model
            .apply(&ReferenceScene::create_cube(
                1,
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                8.0,
                255
            ))
            .map_err(|error| error.to_string()),
        Err("mesh needs a space scene; the scene is level".to_owned())
    );
}
