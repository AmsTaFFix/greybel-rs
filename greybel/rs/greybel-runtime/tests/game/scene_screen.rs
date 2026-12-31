use greybel_terminal_extension::Area;

use super::parity::decode_png;
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::level_program::LevelProgram;
use crate::support::scene_parity::SceneParity;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SCREEN_TEXT: Area = Area {
    x: 2,
    y: 82,
    width: 48,
    height: 12,
};
const NO_TEXT: Area = Area {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};

#[test]
fn should_draw_the_screen_layer_of_a_level_and_a_space_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let programs = [
            (
                "level",
                LevelProgram::create_screen_level("scene.Level", "40, 90, 40, -30", "ff000040"),
            ),
            (
                "space",
                LevelProgram::create_screen_level("scene.Space", "24, 0, 40, 0", "00000000"),
            ),
        ];
        let mut failures = Vec::new();

        for (name, source) in programs {
            let (difference, _) =
                compare_with_simulator(port, &source, &format!("screen-{name}"), SCREEN_TEXT).await;

            if let Some(failure) = difference {
                failures.push(format!("{name}: {failure}"));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_place_image_pivots_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let (difference, _) = compare_with_simulator(port, PIVOT_PROGRAM, "pivots", NO_TEXT).await;

        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
fn should_draw_a_still_image_changed_after_its_upload_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let (difference, _) =
            compare_with_simulator(port, STILL_CHANGE_PROGRAM, "still-change", NO_TEXT).await;

        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
fn should_draw_an_image_created_before_the_palette_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let (difference, output) =
            compare_with_simulator(port, EARLY_IMAGE_PROGRAM, "early-image", NO_TEXT).await;

        assert!(output.contains("failures 0"), "{output}");
        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_a_status_bar_as_screen_sprites_and_as_billboards() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = LevelProgram::create_grid(STATUS_BAR_BODY);
        let mut harness = Harness::new(&[(MAIN, source.as_str())]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");

        let phases: Vec<Vec<u64>> = {
            let frames = harness.terminal.game_frames.borrow();
            let shows: Vec<u64> = frames
                .iter()
                .filter(|frame| frame.show_count == Some(1))
                .filter_map(|frame| {
                    (frame.command_character_count? > 100).then_some(frame.extension_microseconds?)
                })
                .collect();

            let start = shows.len().saturating_sub(80);

            vec![
                shows[start..start + 40].to_vec(),
                shows[start + 40..].to_vec(),
            ]
        };
        let median = |samples: &[u64]| -> u64 {
            let mut values = samples.to_vec();

            values.sort_unstable();

            values[values.len() / 2]
        };

        println!(
            "STATUS_SCREEN_HOOK_MEDIAN_US={} STATUS_BILLBOARD_HOOK_MEDIAN_US={}",
            median(&phases[0]),
            median(&phases[1])
        );

        for line in output.lines().filter(|line| line.starts_with("STATUS_")) {
            println!("{line}");
        }
    });
}

#[test]
fn should_draw_a_scene_screen_layer_over_the_flash_and_the_zoomed_camera_as_the_simulator_in_the_game()
 {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let (difference, output) =
            compare_with_simulator(port, LAYER_PROGRAM, "flat-screen-layer", NO_TEXT).await;

        assert!(output.contains("failures 0"), "{output}");
        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
fn should_move_camera_layer_objects_by_their_scroll_factors_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let (difference, output) =
            compare_with_simulator(port, PARALLAX_PROGRAM, "flat-parallax", NO_TEXT).await;

        assert!(output.contains("failures 0"), "{output}");
        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
fn should_draw_images_after_a_partial_palette_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let (difference, output) =
            compare_with_simulator(port, PARTIAL_PALETTE_PROGRAM, "partial-palette", NO_TEXT).await;

        assert!(output.contains("failures 0"), "{output}");
        assert!(difference.is_none(), "{difference:?}");
    });
}

#[test]
fn should_hide_one_of_several_sprites_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut failures = Vec::new();

        for (name, source) in [
            ("hide-scene", HIDE_SCENE_PROGRAM),
            ("hide-level", HIDE_LEVEL_PROGRAM),
        ] {
            let (difference, output) = compare_with_simulator(port, source, name, NO_TEXT).await;

            assert!(output.contains("failures 0"), "{name}: {output}");

            if let Some(failure) = difference {
                failures.push(format!("{name}: {failure}"));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

/// The smoothed texts on the left are compared loosely, as other scene texts; the sharp texts on the right are
/// compared as the other objects.
#[test]
fn should_draw_sharp_texts_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let smooth_texts = Area {
            x: 0,
            y: 0,
            width: 80,
            height: 112,
        };
        let (difference, output) = compare_with_simulator_at(
            port,
            SHARP_TEXT_PROGRAM,
            "sharp-text",
            smooth_texts,
            (1000, 600),
        )
        .await;

        assert!(output.contains("failures 0"), "{output}");
        assert!(difference.is_none(), "{difference:?}");
    });
}

async fn compare_with_simulator(
    port: u16,
    source: &str,
    name: &str,
    text_area: Area,
) -> (Option<String>, String) {
    compare_with_simulator_at(port, source, name, text_area, (WIDTH, HEIGHT)).await
}

async fn compare_with_simulator_at(
    port: u16,
    source: &str,
    name: &str,
    text_area: Area,
    (width, height): (u32, u32),
) -> (Option<String>, String) {
    let mut harness = Harness::new(&[(MAIN, source)]);
    let launch = harness.launch_in_game_with_capture(
        port,
        false,
        Some(GameCapture {
            width,
            height,
            frames: false,
        }),
    );
    let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
    let output = harness.terminal.print_log.borrow().join("\n");

    assert_eq!(exit, Ok(Exit::Completion), "{name}: {output}");

    let screenshot = harness
        .request_on_io(&CaptureGameTerminal { width, height })
        .await
        .expect("a game screenshot");
    let image = decode_png(&screenshot.png.0);
    let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
    let difference = parity.compare(&image.rgba, image.width, text_area);
    let folder = parity.save(name, &image.rgba, image.width);

    std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
        .expect("the screenshot writes");
    println!(
        "SCREEN_PARITY {name} differing {} of {} ({} outside the text), largest {}; images in {}",
        difference.count,
        difference.total,
        difference.outside_count,
        difference.largest,
        folder.display()
    );

    let failure = (difference.outside_count * 100 > difference.total * 3).then(|| {
        format!(
            "{} of {} scene pixels outside the text differ; images in {}",
            difference.outside_count,
            difference.total,
            folder.display()
        )
    });

    (failure, output)
}

const PIVOT_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["00000000", "d03030", "30a0d0", "f0f0f0", "40c040"])
pixels = scene.encode([0, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4])
feet = scene.Image.create(4, 4, pixels, 2, 4)
plain = scene.Image.create(4, 4, pixels)
moved = scene.Image.create(4, 4, pixels)
view = scene.Scene.create(160.5, 20.5, 64, 40, 3, "101820")
view.add_sprite(feet, 8, 16)
view.add_sprite(feet, 16, 8, null, 0, 0)
view.add_sprite(plain, 28, 9)
frame = view.add_sprite(plain, 40, 16)
frame.set_image(feet, 2, 2, 2, 2)
turned = view.add_sprite(feet, 52, 16)
turned.rotate(90)
later = view.add_sprite(moved, 8, 32)
moved.set_pivot(4, 4)
view.show
wait(1)
"#;

const STATUS_BAR_BODY: &str = r#"bar_image = scene.Image.create(320, 32, scene.encode([2] * 10240))
digits = []
for n in range(0, 9)
	digits.push(scene.Image.create(14, 16, scene.encode([7] * 224)))
end for
face_image = scene.Image.create(24, 30, scene.encode([7] * 720))
gun = scene.Image.create(64, 48, scene.encode([1] * 3072), 32, 48)
screen = level.screen
bar = screen.add_sprite(bar_image, 0, 168)
numbers = []
for n in range(0, 5)
	numbers.push(screen.add_sprite(digits[n], 6 + n * 16 + floor(n / 3) * 80, 176))
end for
face = screen.add_sprite(face_image, 148, 169)
weapon = screen.add_sprite(gun, 160, 168)
weapon.set_order(-1)
level.show
wait(0.5)
frames = []
for n in range(1, 40)
	start = time
	level.camera.move(64 + n * 6, 64, 41, n * 2)
	numbers[2].set_image(digits[n % 10])
	numbers[5].set_image(digits[(n * 3) % 10])
	face.set_image(face_image)
	weapon.y = 168 + n % 6
	level.place([weapon])
	level.show
	frames.push((time - start) * 1000000)
	wait(0.05)
end for
print("STATUS_SCREEN_FRAME_US=" + median(frames))
for object in numbers + [bar, face, weapon]
	object.destroy
end for
boards = [level.add_billboard(bar_image, 0, 0, 0, 0.05)]
for n in range(0, 5)
	boards.push(level.add_billboard(digits[n], 0, 0, 0, 0.05))
end for
boards.push(level.add_billboard(face_image, 0, 0, 0, 0.05))
boards.push(level.add_billboard(gun, 0, 0, 0, 0.05))
level.show
wait(0.5)
frames = []
for n in range(1, 40)
	start = time
	angle = n * 2
	x = 64 + n * 6
	level.camera.move(x, 64, 41, angle)
	forward_x = cos(angle * pi / 180)
	forward_y = sin(angle * pi / 180)
	for index in range(0, boards.len - 1)
		board = boards[index]
		across = (index - 4) * 0.8
		board.x = x + forward_x * 8 - forward_y * across
		board.y = 64 + forward_y * 8 + forward_x * across
		board.z = 41 - 3 + (index == 8) * (n % 6) * 0.05
	end for
	boards[3].set_image(digits[n % 10])
	boards[6].set_image(digits[(n * 3) % 10])
	level.place(boards)
	level.show
	frames.push((time - start) * 1000000)
	wait(0.05)
end for
print("STATUS_BILLBOARD_FRAME_US=" + median(frames))
"#;

/// Index 5 is outside the palette and draws transparent.
const EARLY_IMAGE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
early = scene.Image.create(4, 4, scene.encode([1, 1, 2, 2, 1, 5, 5, 2, 3, 5, 5, 3, 3, 3, 1, 1]))
early.fill(0, 0, 2, 1, 4)
early.patch(3, 3, 1, 1, [5])
scene.palette(["00000000", "d03030", "30a0d0", "f0f0f0", "40c040"])
view = scene.Scene.create(160, 20, 64, 40, 3, "101820")
view.add_sprite(early, 8, 8)
large = view.add_sprite(early, 24, 8)
large.scale(4, 4)
view.show
wait(1)
print("failures " + term.state.failure_count)
"#;

/// The hook treats an image as static after 60 unchanged shows.
const STILL_CHANGE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["101820", "d03030", "30a0d0", "f0f0f0"])
picture = scene.Image.create(48, 32, scene.encode([1]) * 1536)
dot = scene.Image.create(1, 1, scene.encode([3]))
view = scene.Scene.create(160, 20, 64, 40, 3, "101820")
view.add_sprite(picture, 8, 4)
marker = view.add_sprite(dot, 0, 38)
view.show
quiet = function()
	for n in range(1, 60)
		marker.move(n % 64, 38)
		view.show
		wait(0.01)
	end for
end function
quiet
picture.fill(0, 0, 24, 32, 2)
view.show
quiet
picture.fill(24, 16, 24, 16, 3)
view.show
quiet
wait(1)
"#;

/// The camera's position and zoom put texel edges off pixel centers, where the game and the simulator may round apart.
const LAYER_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
scene.palette(["00000000", "d03030", "30a0d0", "f0f0f0", "40c040"])
tile = scene.Image.create(4, 4, scene.encode([1, 2, 1, 2, 2, 1, 2, 1, 3, 3, 4, 4, 4, 4, 3, 3]))
view = scene.Scene.create(160, 20, 64, 40, 3, "101820")
for n in range(0, 7)
	view.add_sprite(tile, n * 9, 18)
end for
view.add_rectangle(4, 4, 10, 6, "d03030")
view.screen.add_rectangle(0, 32, 64, 8, "404040")
view.screen.add_sprite(tile, 2, 34)
view.screen.add_circle(56, 36, 3, "f0d040")
view.camera.move(40.3, 24.3, 1.5)
view.flash("0000ff60")
view.show
wait(1)
print("failures " + term.state.failure_count)
"#;

/// Each sprite's factors take a part of the camera's movement; texel edges stay off pixel centers.
const PARALLAX_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
scene.palette(["00000000", "d03030", "30a0d0", "f0f0f0", "40c040"])
tile = scene.Image.create(4, 4, scene.encode([1, 2, 1, 2, 2, 1, 2, 1, 3, 3, 4, 4, 4, 4, 3, 3]))
view = scene.Scene.create(160, 20, 64, 40, 3, "101820")
factors = [0, 0.25, 0.5, 1, -0.5, 2]
for index in range(0, factors.len - 1)
	sprite = view.add_sprite(tile, 28.1, 8.1 + index * 5)
	sprite.set_scroll(factors[index], factors[index] / 2)
end for
view.camera.move(40.3, 24.3, 1.5)
view.show
wait(1)
print("failures " + term.state.failure_count)
"#;

/// Indices 4 and 5 are transparent between the palette's end and the extending color 6; index 7 is outside it.
const PARTIAL_PALETTE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
scene.palette(["101820", "d03030", "30a0d0", "f0f0f0"])
strip = scene.Image.create(8, 2, scene.encode([0, 1, 2, 3, 4, 5, 6, 7, 7, 6, 5, 4, 3, 2, 1, 0]))
view = scene.Scene.create(160, 20, 64, 40, 3, "203040")
sprite = view.add_sprite(strip, 4, 4)
sprite.scale(7, 7)
view.show
wait(0.5)
scene.palette(["40c040", "f0d040"], 2)
scene.palette(["8040c0"], 6)
view.show
wait(1)
print("failures " + term.state.failure_count)
"#;

/// Each sprite covers 6% of the scene, more than the comparison's tolerance.
const HIDE_SCENE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
scene.palette(["000000", "d03030"])
square = scene.Image.create(12, 12, [1] * 144)
view = scene.Scene.create(160, 20, 64, 40, 3, "101820")
first = view.add_sprite(square, 4, 14)
middle = view.add_sprite(square, 26, 14)
last = view.add_sprite(square, 48, 14)
view.show
wait(0.5)
middle.hide(1)
view.show
wait(0.5)
middle.hide(0)
first.hide(1)
last.hide(1)
view.show
wait(1)
print("failures " + term.state.failure_count)
"#;

const HIDE_LEVEL_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
scene.palette(["000000", "d03030"])
square = scene.Image.create(12, 12, [1] * 144)
level = scene.Level.create(160, 20, 64, 40, 3, "101820")
left = level.screen.add_sprite(square, 8, 14)
right = level.screen.add_sprite(square, 40, 14)
level.show
wait(0.5)
left.hide(1)
level.show
wait(1)
print("failures " + term.state.failure_count)
"#;

const SHARP_TEXT_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
view = scene.Scene.create(20, 10, 160, 112, 4, "101820")
lines = ["SCORE 12340", "TIME 1:23", "RINGS 42"]
top = 1
for size in [8, 10, 12]
	for line in lines
		view.add_text(line, 1, top, size, "f0f0f0")
		view.add_text(line, 81, top, size, "f0f0f0", 1)
		top += size + 2
	end for
	top += 2
end for
view.show
wait(1)
print("failures " + term.state.failure_count)
"#;
