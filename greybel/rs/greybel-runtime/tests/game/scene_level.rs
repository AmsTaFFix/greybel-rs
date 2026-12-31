use greybel_terminal_extension::Area;

use super::parity::decode_png;
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::level_program::LevelProgram;
use crate::support::scene_parity::SceneParity;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
const NO_TEXT: Area = Area {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};
const HEIGHT: u32 = 360;
const LEVEL_VIEWS: [(&str, &str, &str); 3] = [
    ("west", "24, 0, 40, 0", "00000000"),
    ("southwest", "40, 90, 40, -30", "00000000"),
    ("northeast", "230, -100, 48, 150", "ff000040"),
];

/// The first shift is the baseline for comparisons.
const SHIFTS: [i32; 3] = [0, 40, -40];

const SPACE_VIEWS: [(&str, &str); 3] = [
    ("west", "24, 0, 40, 0"),
    ("pitch-up", "40, 90, 30, -30, null, 25"),
    ("pitch-down", "230, -100, 80, 150, 70, -35"),
];

#[test]
fn should_draw_a_level_as_the_simulator_from_several_camera_positions_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut failures = Vec::new();

        for (name, camera, flash) in LEVEL_VIEWS {
            let source = LevelProgram::create_level(camera, flash);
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

            assert_eq!(exit, Ok(Exit::Completion), "{name}: {output}");

            let screenshot = harness
                .request_on_io(&CaptureGameTerminal {
                    width: WIDTH,
                    height: HEIGHT,
                })
                .await
                .expect("a game screenshot");
            let image = decode_png(&screenshot.png.0);
            let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
            let difference = parity.compare(&image.rgba, image.width, NO_TEXT);
            let folder = parity.save(&format!("level-{name}"), &image.rgba, image.width);

            std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
                .expect("the screenshot writes");
            println!(
                "LEVEL_PARITY {name} differing {} of {}, largest {}; images in {}",
                difference.count,
                difference.total,
                difference.largest,
                folder.display()
            );

            if difference.count * 100 > difference.total * 3 {
                failures.push(format!(
                    "{name}: {} of {} scene pixels differ; images in {}",
                    difference.count,
                    difference.total,
                    folder.display()
                ));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_move_the_level_picture_by_the_camera_shift_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut failures = Vec::new();
        let mut views = Vec::new();

        for shift in SHIFTS {
            let name = format!("shift{shift}");
            let source = LevelProgram::create_level(
                &format!("24, 0, 40, 0, null, null, {shift}"),
                "00000000",
            );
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

            assert_eq!(exit, Ok(Exit::Completion), "{name}: {output}");

            let screenshot = harness
                .request_on_io(&CaptureGameTerminal {
                    width: WIDTH,
                    height: HEIGHT,
                })
                .await
                .expect("a game screenshot");
            let image = decode_png(&screenshot.png.0);
            let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
            let difference = parity.compare(&image.rgba, image.width, NO_TEXT);
            let folder = parity.save(&format!("level-{name}"), &image.rgba, image.width);

            println!(
                "SHIFT_PARITY {name} differing {} of {}, largest {}; images in {}",
                difference.count,
                difference.total,
                difference.largest,
                folder.display()
            );

            if difference.count * 100 > difference.total * 3 {
                failures.push(format!(
                    "{name}: {} of {} scene pixels differ from the simulator; images in {}",
                    difference.count,
                    difference.total,
                    folder.display()
                ));
            }

            views.push((
                shift,
                parity.width as usize,
                parity.read_scene(&image.rgba, image.width),
            ));
        }

        let (_, width, level) = &views[0];

        for (shift, _, view) in &views[1..] {
            let rows = level.len() / width - shift.unsigned_abs() as usize;
            let (moved, unmoved) = if *shift > 0 {
                (
                    &view[shift.unsigned_abs() as usize * width..],
                    &level[..rows * width],
                )
            } else {
                (
                    &view[..rows * width],
                    &level[shift.unsigned_abs() as usize * width..],
                )
            };
            let count = moved
                .iter()
                .zip(unmoved)
                .filter(|(moved, unmoved)| {
                    (0..3).any(|channel| {
                        moved[channel].abs_diff(unmoved[channel]) > SceneParity::TOLERANCE
                    })
                })
                .count();

            println!("SHIFT_MOVE {shift} differing {count} of {}", moved.len());

            if count * 100 > moved.len() * 3 {
                failures.push(format!(
                    "shift {shift}: {count} of {} pixels differ from the unshifted view moved by {shift} rows",
                    moved.len()
                ));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_draw_a_space_as_the_simulator_from_several_camera_positions_and_pitches_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut failures = Vec::new();

        for (name, camera) in SPACE_VIEWS {
            let source = LevelProgram::create_space(camera);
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

            assert_eq!(exit, Ok(Exit::Completion), "{name}: {output}");

            let screenshot = harness
                .request_on_io(&CaptureGameTerminal {
                    width: WIDTH,
                    height: HEIGHT,
                })
                .await
                .expect("a game screenshot");
            let image = decode_png(&screenshot.png.0);
            let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
            let difference = parity.compare(&image.rgba, image.width, NO_TEXT);
            let folder = parity.save(&format!("space-{name}"), &image.rgba, image.width);

            std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
                .expect("the screenshot writes");
            println!(
                "SPACE_PARITY {name} differing {} of {}, largest {}; images in {}",
                difference.count,
                difference.total,
                difference.largest,
                folder.display()
            );

            if difference.count * 100 > difference.total * 3 {
                failures.push(format!(
                    "{name}: {} of {} scene pixels differ; images in {}",
                    difference.count,
                    difference.total,
                    folder.display()
                ));
            }
        }

        assert!(failures.is_empty(), "{failures:?}");
    });
}

#[test]
fn should_draw_only_after_a_show_that_changed_the_level_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = LevelProgram::create_grid(SHOW_COMPARISON_BODY);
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

        let times: Vec<(u32, u64)> = harness
            .terminal
            .game_frames
            .borrow()
            .iter()
            .filter(|frame| frame.show_count == Some(1))
            .filter_map(|frame| {
                Some((
                    frame.command_character_count?,
                    frame.extension_microseconds?,
                ))
            })
            .collect();

        assert!(times.len() >= 41, "shows: {times:?}");

        let start = times.len() - 40;
        let median = |phase: &[(u32, u64)]| -> u64 {
            let mut samples: Vec<u64> = phase.iter().map(|(_, time)| *time).collect();

            samples.sort_unstable();

            samples[samples.len() / 2]
        };
        let with_motion = median(&times[start..start + 20]);
        let without_motion = median(&times[start + 20..start + 40]);

        println!(
            "LEVEL_SHOW_CHANGED_MEDIAN_US={with_motion} LEVEL_SHOW_UNCHANGED_MEDIAN_US={without_motion}"
        );
        assert!(
            without_motion * 4 < with_motion,
            "an unchanged show costs {without_motion} µs, a changed one {with_motion} µs: {times:?}"
        );
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_level_and_place_batch_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = LevelProgram::create_grid(MEASURE_BODY);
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

        let mut times: Vec<u64> = harness
            .terminal
            .game_frames
            .borrow()
            .iter()
            .filter(|frame| frame.show_count == Some(1))
            .filter_map(|frame| {
                (frame.command_character_count? > 100).then_some(frame.extension_microseconds?)
            })
            .skip(1)
            .take(60)
            .collect();

        times.sort_unstable();
        println!("LEVEL_HOOK_US={times:?}");
        println!("LEVEL_HOOK_MEDIAN_US={}", times[times.len() / 2]);

        for line in output.lines().filter(|line| line.starts_with("LEVEL_")) {
            println!("{line}");
        }

        for (name, length) in
            LevelProgram::list_place_line_lengths(&harness.terminal.print_log.borrow())
        {
            println!("LINE_{name}_CHARS={length}");
        }
    });
}

const SHOW_COMPARISON_BODY: &str = r#"for n in range(1, 20)
	level.camera.move(64 + n * 8, 64, 41, n * 3)
	level.show
	wait(0.1)
end for
for n in range(1, 20)
	level.show
	wait(0.1)
end for
wait(0.3)
"#;

const MEASURE_BODY: &str = r#"frames = []
for n in range(1, 60)
	start = time
	level.camera.move(64 + n * 12, 64 + (n % 20) * 6, 41, n * 4)
	for imp in imps
		imp.x += 2
	end for
	level.place(imps)
	level.show
	frames.push((time - start) * 1000000)
	wait(0.05)
end for
print("LEVEL_FRAME_US=" + median(frames))
wait(0.5)
level.destroy
ball = scene.Image.create(8, 8, scene.encode([1, 2, 3, 1, 2, 3, 1, 2] * 8))
measure = function(view, objects, kind, count)
	fields = []
	places = []
	place_shows = []
	moves = []
	move_shows = []
	for n in range(1, 30)
		start = time
		for i in range(0, count - 1)
			object = objects[i]
			object.x = (i * 13 + n) % 312
			object.y = (i * 7 + n) % 192
		end for
		fields.push((time - start) * 1000000)
		start = time
		view.place(objects)
		places.push((time - start) * 1000000)
		start = time
		view.show
		place_shows.push((time - start) * 1000000)
		wait(0.05)
		start = time
		if kind == "FLAT" then
			for i in range(0, count - 1)
				objects[i].move((i * 13 + n + 1) % 312, (i * 7 + n + 1) % 192)
			end for
		else
			for i in range(0, count - 1)
				objects[i].move((i * 13 + n + 1) % 312, (i * 7 + n + 1) % 192, 0)
			end for
		end if
		moves.push((time - start) * 1000000)
		start = time
		view.show
		move_shows.push((time - start) * 1000000)
		wait(0.05)
	end for
	prefix = "LEVEL_" + kind + "_" + count + "_"
	print(prefix + "FIELDS_US=" + median(fields) + " " + prefix + "PLACE_US=" + median(places) + " " + prefix + "PLACE_SHOW_US=" + median(place_shows) + " " + prefix + "MOVES_US=" + median(moves) + " " + prefix + "MOVE_SHOW_US=" + median(move_shows))
end function
for count in [50, 200]
	view = scene.Scene.create(0, 0, 320, 200, 1)
	sprites = []
	for i in range(0, count - 1)
		sprites.push(view.add_sprite(ball, (i * 13) % 312, (i * 7) % 192))
	end for
	view.show
	measure(view, sprites, "FLAT", count)
	view.destroy
	level = scene.Level.create(0, 0, 320, 200, 1)
	billboards = []
	for i in range(0, count - 1)
		billboards.push(level.add_billboard(ball, (i * 13) % 312, (i * 7) % 192, 0))
	end for
	level.show
	measure(level, billboards, "BILLBOARD", count)
	level.destroy
	space = scene.Space.create(0, 0, 320, 200, 1)
	meshes = []
	for i in range(0, count - 1)
		meshes.push(space.add_mesh([[0, 0, 0, 0, 0], [4, 0, 0, 8, 0], [0, 4, 0, 0, 8], [0, 0, 4, 8, 8]], [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]], ball, (i * 13) % 312, (i * 7) % 192, 0))
	end for
	space.show
	measure(space, meshes, "MESH", count)
	space.destroy
end for
"#;
