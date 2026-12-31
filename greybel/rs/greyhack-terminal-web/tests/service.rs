use greybel_io::{PrintOptions, TextScreen};
use greybel_terminal_extension::{Area, Command, CommandBatch, DockSide, SceneRectangle};
use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME};
use text_mesh_webgl::Vertex;

use crate::support::create_output;
use crate::support::service::page::{LineLimits, Material, Region, Scene, Scroll, Textures};
use crate::support::service::{
    TerminalHarness, assert_close, create_game_scene_commands, create_scene_commands,
    create_scene_commands_at, create_scene_commands_in, create_viewport, measure_scene, read_pixel,
};

#[test]
fn should_give_the_page_every_atlas_of_the_fonts_and_the_sprite_sheet() {
    let harness = TerminalHarness::new();
    let atlases: usize = TERMINAL_TEXT
        .font_set
        .fonts
        .iter()
        .map(|font| font.atlas.map_or(0, |atlas| usize::from(atlas.count)))
        .sum();

    let response_future = harness.page.send(&Textures {}).expect("sent");
    let textures = harness.wait(response_future).expect("textures");

    let sheet = TERMINAL_TEXT.sprite_sheet;

    assert_eq!(
        (
            textures.atlases.len(),
            textures.sprite_sheet.width,
            textures.sprite_sheet.rgba.len()
        ),
        (atlases, u32::from(sheet.width), sheet.rgba.len())
    );
    for atlas in &textures.atlases {
        assert_eq!(atlas.alpha.len(), (atlas.width * atlas.height) as usize);
    }
}

#[test]
fn should_request_the_page_to_draw_again_when_the_output_changes() {
    let harness = TerminalHarness::new();

    harness.print("hello");

    assert_eq!(harness.redraws.get(), 1);
}

#[test]
fn should_send_the_shown_text_without_command_lines_after_each_output_batch() {
    let harness = TerminalHarness::new();

    harness.print("one");
    harness.print(&format!(
        "{}\ntwo",
        CommandBatch::write_commands(&[Command::Show])
    ));

    assert_eq!(
        *harness.screen_texts.borrow(),
        [
            "one\n",
            "one\nterminal extension: command 0 (show): there is no scene\ntwo\n"
        ]
    );
}

#[test]
fn should_draw_the_output_in_device_pixels_with_the_games_sampling() {
    let harness = TerminalHarness::new();

    harness.print("hello");

    let scene = harness.draw();

    let background = TERMINAL_THEME.background;

    assert_eq!(
        (
            scene.frame.width,
            scene.frame.height,
            scene.frame.projection.len(),
            scene.frame.samples.len(),
            scene.frame.anisotropy,
            [
                scene.frame.background.r,
                scene.frame.background.g,
                scene.frame.background.b
            ],
        ),
        (
            2000,
            600,
            16,
            2,
            16,
            [background.r, background.g, background.b]
        )
    );
    assert!(
        scene
            .meshes
            .iter()
            .any(|mesh| matches!(mesh.material, Material::Font { .. }))
    );
    for mesh in &scene.meshes {
        assert!(!mesh.vertices.is_empty());
        assert_eq!(mesh.vertices.len() % (4 * Vertex::STRIDE), 0);
    }
}

#[test]
fn should_carry_and_compose_the_shown_placements() {
    let harness = TerminalHarness::new();

    harness.print(&create_scene_commands());

    let scene = harness.draw();
    let placement = &scene.placements[0];

    assert_eq!(scene.placements.len(), 1);
    assert_eq!(
        (
            placement.id,
            placement.version,
            placement.x,
            placement.y,
            placement.width,
            placement.height,
            placement.scale,
            placement.rgba.as_ref(),
        ),
        (
            1,
            1,
            3,
            4,
            2,
            1,
            1.5,
            [255, 0, 0, 255, 0, 255, 0, 255].as_slice(),
        )
    );

    let image = harness.paint();
    let pixel = |x, y| {
        let offset = (y * image.width as usize + x) * 4;

        &image.rgba[offset..offset + 4]
    };

    assert_eq!(image.placements, scene.placements);
    assert_eq!(pixel(6, 8), [255, 0, 0, 255]);
    assert_eq!(pixel(9, 8), [0, 255, 0, 255]);

    let region = scene.region.expect("a region");

    assert_eq!(
        (
            region.y,
            region.width,
            region.height,
            region.text_y,
            region.text_height
        ),
        (0.0, 1000.0, 5.5, 21.5, 278.5)
    );
}

#[test]
fn should_offset_the_region_to_the_bottom() {
    let harness = TerminalHarness::new();

    harness.print(&format!(
        "{}\n{}",
        CommandBatch::write_commands(&[Command::Dock {
            side: DockSide::Bottom
        }]),
        create_scene_commands()
    ));

    let scene = harness.draw();
    let region = scene.region.expect("a region");

    assert_eq!(
        (region.y, region.height, region.text_y, region.text_height),
        (294.5, 5.5, 0.0, 278.5)
    );

    let image = harness.paint();
    let offset = (597 * image.width as usize + 6) * 4;

    assert_eq!(&image.rgba[offset..offset + 4], [255, 0, 0, 255]);
}

#[test]
fn should_not_follow_new_output_while_scroll_is_locked() {
    let harness = TerminalHarness::new();

    harness.print(&create_output(40));

    let before = harness.draw();

    harness.print(&CommandBatch::write_commands(&[Command::ScrollLock {
        is_locked: true,
    }]));
    harness.print(&create_output(40));

    let scroll_lock_view = harness.draw();

    assert_eq!(scroll_lock_view.meshes, before.meshes);

    harness.page.send(&Scroll { delta: -200.0 }).expect("sent");

    assert_ne!(harness.draw().meshes, scroll_lock_view.meshes);
}

#[test]
fn should_draw_nothing_before_the_program_prints() {
    let harness = TerminalHarness::new();

    let scene = harness.draw();

    assert!(scene.meshes.is_empty());
}

#[test]
fn should_draw_what_it_was_scrolled_to() {
    let harness = TerminalHarness::new();

    harness.print(&create_output(40));

    let following_scene = harness.draw();

    harness.page.send(&Scroll { delta: -200.0 }).expect("sent");

    let scrolled_scene = harness.draw();

    assert_ne!(scrolled_scene.meshes, following_scene.meshes);
}

#[test]
fn should_draw_long_lines_cut_by_the_line_limits_set() {
    let harness = TerminalHarness::new();
    let vertices =
        |scene: Scene| -> usize { scene.meshes.iter().map(|mesh| mesh.vertices.len()).sum() };

    harness.print(&"<color=#ff0000>x</color>".repeat(250));

    let game = vertices(harness.draw());

    harness.set_line_limits(Some(LineLimits {
        text_per_line: 256,
        tags_per_line: None,
    }));

    let limited_count = vertices(harness.draw());

    assert!(limited_count < game, "{limited_count} < {game}");
    assert_eq!(harness.redraws.get(), 2);
}

#[test]
fn should_give_a_collapsed_region_s_height_to_the_text_area() {
    let harness = TerminalHarness::new();

    harness.print(&create_scene_commands());
    harness.print(&create_output(40));

    let expanded = harness.draw();

    harness.set_region_collapse(true);

    let collapsed = harness.draw();
    let collapsed_image = harness.paint();
    let region = collapsed.region.expect("a region");

    assert_eq!(
        (region.y, region.height, region.text_y, region.text_height),
        (0.0, 0.0, 16.0, 284.0)
    );
    assert_eq!(collapsed.placements, expanded.placements);
    assert_ne!(collapsed.meshes, expanded.meshes);
    assert!(
        collapsed_image.rgba.0[..(32 * collapsed_image.width as usize * 4)]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..] == collapsed_image.rgba.0[..4]),
        "the collapsed region and its bar show the background"
    );

    harness.set_region_collapse(false);

    let expanded_again = harness.draw();

    assert_eq!(expanded_again.region, expanded.region);
    assert_eq!(expanded_again.meshes, expanded.meshes);
    assert_eq!(harness.redraws.get(), 4);
}

#[test]
fn should_show_text_only_in_its_text_area() {
    let harness = TerminalHarness::new();

    harness.print(&create_output(40));
    harness.print(&create_scene_commands());

    let image = harness.paint();
    let background = &image.rgba.0[..4];
    let row = |y: usize| {
        let width = image.width as usize * 4;

        &image.rgba.0[y * width..(y + 1) * width]
    };

    assert!(
        (0..43).filter(|&y| !(8..11).contains(&y)).all(|y| row(y)
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..] == *background)),
        "the region and its bar show no text"
    );
    assert!(
        (43..600).any(|y| row(y)
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[..] != *background)),
        "the text area shows text"
    );
}

#[test]
fn should_show_the_scene_and_lines_of_a_screen_s_output() {
    let harness = TerminalHarness::new();
    let mut screen = TextScreen::default();
    let options = PrintOptions {
        new_line: true,
        replace: false,
    };

    screen.print(&create_scene_commands(), options);
    screen.clear();
    screen.print("hello", options);
    harness.print("replaced");
    harness.show_screen(&screen.to_output());

    let scene = harness.draw();

    assert_eq!(scene.placements.len(), 1);
    assert_eq!(scene.placements[0].rgba.0, [255, 0, 0, 255, 0, 255, 0, 255]);
    assert_eq!(
        harness.screen_texts.borrow().last().map(String::as_str),
        Some("hello\n")
    );

    harness.print(&CommandBatch::write_commands(&[
        Command::SetSprite {
            object: 1,
            image: 1,
            source: Area {
                x: 1,
                y: 0,
                width: 1,
                height: 1,
            },
        },
        Command::Show,
    ]));

    assert_eq!(
        harness.draw().placements[0].rgba.0,
        [0, 255, 0, 255, 0, 0, 0, 255]
    );
}

#[test]
fn should_show_a_new_screen_for_a_screen_of_no_output() {
    let harness = TerminalHarness::new();

    harness.print(&create_scene_commands());
    harness.show_screen(&[]);

    assert_eq!(harness.draw().placements, []);
    assert_eq!(
        harness.screen_texts.borrow().last().map(String::as_str),
        Some("")
    );
}

#[test]
fn should_center_a_terminal_smaller_than_the_canvas_with_equal_margins() {
    let harness = TerminalHarness::new();

    harness.set_terminal_size(Some([600, 200]));
    harness.print(&create_scene_commands());

    let scene = harness.draw();
    let image = harness.paint();
    let region = scene.region.expect("a region");

    assert_eq!((scene.placements[0].x, scene.placements[0].y), (3, 4));
    assert_eq!(
        region,
        Region {
            x: 200.0,
            y: 50.0,
            width: 600.0,
            height: 5.5,
            text_y: 71.5,
            text_height: 178.5,
        }
    );
    assert_eq!(scene.frame.projection[12], -1.0 + 0.4);
    assert_eq!(scene.frame.projection[13], 1.0 - 1.0 / 3.0);
    assert_eq!((image.width, image.height), (2000, 600));
    assert_eq!(image.placements, scene.placements);
    assert_eq!(read_pixel(&image, 407, 109), [255, 0, 0, 255]);
    assert_eq!(read_pixel(&image, 410, 109), [0, 255, 0, 255]);
    assert_eq!(read_pixel(&image, 5, 109), read_pixel(&image, 1995, 109));
}

#[test]
fn should_cut_a_larger_terminal_equally_across_and_at_the_top_above_a_region_docked_at_the_top() {
    let harness = TerminalHarness::new();

    harness.set_terminal_size(Some([1400, 500]));
    harness.print(&create_scene_commands_at(1394.0, 4.0));

    let scene = harness.draw();
    let image = harness.paint();
    let region = scene.region.expect("a region");

    assert_eq!((region.x, region.y), (-200.0, -200.0));
    assert_eq!(region.text_y + region.text_height, 300.0);
    assert_eq!((scene.placements[0].x, scene.placements[0].y), (1394, 4));
    assert_eq!((image.width, image.height), (2000, 600));
    assert_ne!(read_pixel(&image, 1999, 0), [255, 0, 0, 255]);
}

#[test]
fn should_cut_a_higher_terminal_at_the_bottom_below_a_region_docked_at_the_bottom() {
    let harness = TerminalHarness::new();

    harness.set_terminal_size(Some([1400, 500]));
    harness.print(&format!(
        "{}\n{}",
        CommandBatch::write_commands(&[Command::Dock {
            side: DockSide::Bottom
        }]),
        create_scene_commands()
    ));

    let region = harness.draw().region.expect("a region");

    assert_eq!((region.x, region.text_y), (-200.0, 0.0));
    assert!(
        region.y > 300.0,
        "the region at the terminal's bottom is cut: {region:?}"
    );
}

#[test]
fn should_cut_a_higher_terminal_without_a_region_at_the_top() {
    let harness = TerminalHarness::new();

    harness.set_terminal_size(Some([1400, 500]));
    harness.print(&create_output(40));

    let region = harness.draw().region.expect("a region");

    assert_eq!((region.x, region.text_y), (-200.0, -200.0));
    assert_eq!(region.text_y + region.text_height, 300.0);
}

#[test]
fn should_honor_a_program_s_negative_scene_position_at_the_terminal_s_size() {
    let harness = TerminalHarness::new();

    harness.print(&create_scene_commands_at(-1.0, -1.0));

    let scene = harness.draw();
    let image = harness.paint();

    assert_eq!((scene.placements[0].x, scene.placements[0].y), (-1, -1));
    assert_eq!(scene.region.map(|region| region.x), Some(0.0));
    assert_eq!(read_pixel(&image, 0, 0), [255, 0, 0, 255]);
    assert_eq!(read_pixel(&image, 3, 0), [0, 255, 0, 255]);
}

#[test]
fn should_size_a_sized_terminal_by_the_program_s_last_resize_command() {
    let harness = TerminalHarness::new();
    let resize = |width, height| CommandBatch::write_commands(&[Command::Resize { width, height }]);

    harness.print(&resize(700, 250));
    assert_eq!(harness.draw().region.map(|region| region.x), Some(0.0));

    harness.set_terminal_size(Some([600, 200]));
    assert_eq!(
        harness.draw().region.map(|region| (region.x, region.y)),
        Some((150.0, 25.0))
    );

    harness.print(&resize(800, 300));
    assert_eq!(
        harness.draw().region.map(|region| (region.x, region.y)),
        Some((100.0, 0.0))
    );

    harness.set_terminal_size(None);
    assert_eq!(harness.draw().region.map(|region| region.x), Some(0.0));
}

#[test]
fn should_fit_a_scene_larger_than_the_panel_into_its_region_at_the_scene_s_aspect_ratio_and_center_it()
 {
    let harness = TerminalHarness::new();

    harness.print(&create_game_scene_commands());

    let scene = harness.draw();
    let placement = &scene.placements[0];
    let (width, height, region_height) = measure_scene(&scene);

    assert_eq!(
        (placement.x, placement.y, placement.width, placement.height),
        (250, 0, 448, 224)
    );
    assert_close(region_height, 250.0);
    assert_close(height, 250.0);
    assert_close(width, 500.0);

    // A scene pixel is 2.23 image pixels wide, from image pixel 500.
    let image = harness.paint();

    assert_ne!(read_pixel(&image, 498, 0), [255, 0, 0, 255]);
    assert_eq!(read_pixel(&image, 501, 0), [255, 0, 0, 255]);
    assert_eq!(read_pixel(&image, 503, 0), [0, 255, 0, 255]);
}

#[test]
fn should_fit_the_scene_again_when_the_panel_resizes_without_enlarging_it() {
    let harness = TerminalHarness::new();

    harness.print(&create_game_scene_commands());

    let scene = harness.draw_in(create_viewport(800.0, 600.0));
    let (width, height, region_height) = measure_scene(&scene);

    assert_eq!((scene.placements[0].x, scene.placements[0].y), (0, 75));
    assert_close(width, 800.0);
    assert_close(height, 400.0);
    assert_close(region_height, 550.0);

    let scene = harness.draw_in(create_viewport(2000.0, 1000.0));

    assert_eq!((scene.placements[0].x, scene.placements[0].y), (0, 0));
    assert_eq!(measure_scene(&scene), (1792.0, 896.0, 896.0));

    let image = harness.paint_in(create_viewport(800.0, 600.0));

    assert_ne!(read_pixel(&image, 0, 74), [255, 0, 0, 255]);
    assert_eq!(read_pixel(&image, 0, 75), [255, 0, 0, 255]);
    assert_eq!(read_pixel(&image, 2, 75), [0, 255, 0, 255]);
}

#[test]
fn should_fit_the_scene_again_when_the_program_lays_it_out_for_another_terminal_size() {
    let harness = TerminalHarness::new();

    harness.print(&create_game_scene_commands());
    measure_scene(&harness.draw());
    harness.print(&CommandBatch::write_commands(&[
        Command::SceneArea {
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 320,
                height: 224,
            },
            scale: 2.0,
        },
        Command::Show,
    ]));

    let scene = harness.draw();
    let (width, height, region_height) = measure_scene(&scene);

    assert_eq!(
        (scene.placements[0].x, scene.placements[0].width),
        (321, 320)
    );
    assert_close(height, 250.0);
    assert_close(width, 250.0 * 320.0 / 224.0);
    assert_close(region_height, 250.0);
}

#[test]
fn should_scale_the_program_s_scene_position_with_the_scene() {
    let harness = TerminalHarness::new();

    harness.print(&create_scene_commands_in(
        SceneRectangle {
            x: 100.0,
            y: 50.0,
            width: 448,
            height: 224,
        },
        4.0,
    ));

    let scene = harness.draw_in(create_viewport(946.0, 1000.0));

    assert_eq!(
        (scene.placements[0].x, scene.placements[0].y),
        (50, 25 + 236)
    );
    assert_close(scene.placements[0].scale, 2.0);
    assert_close(scene.region.expect("a region").height, 946.0);
}

#[test]
fn should_fit_the_scene_to_a_sized_terminal_that_the_view_centers_and_cuts() {
    let harness = TerminalHarness::new();

    harness.set_terminal_size(Some([1400, 500]));
    harness.print(&create_game_scene_commands());

    let scene = harness.draw();
    let (width, height, _) = measure_scene(&scene);
    let region = scene.region.expect("a region");

    assert_eq!((region.x, region.y), (-200.0, -200.0));
    assert_eq!((scene.placements[0].x, scene.placements[0].y), (250, 0));
    assert_close(height, 450.0);
    assert_close(width, 900.0);
}
