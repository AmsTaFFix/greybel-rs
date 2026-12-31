use greybel_terminal_extension::Area;

use super::parity::{decode_png, measure_rows, pixel};
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::scene_parity::SceneParity;
use crate::support::{Harness, MAIN};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const REGION_HEIGHT: u32 = 128;
/// Matches `RegionLayout::BAR_HEIGHT`.
const BAR_HEIGHT: u32 = 16;

#[test]
fn should_execute_terminal_extension_commands_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
print("available " + greybel.init)
size = term.size
print("size " + (size.width > 0 and size.height > 0))
scene.palette(["ff0000", "00ff00", "0000ff"])
screen = scene.Image.create(4, 4, scene.encode([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
sprite = scene.Image.create(2, 1, scene.encode([1, 2]))
screen.blit(sprite, 0, 0)
screen.columns(sprite, [[2, 1, 3, 0, 0, 21845, 255], [3, 0, 4, 1, 0, 16384, 255]])
view = scene.Scene.create(320, 120, 4, 4, 2)
view.add_sprite(screen, 0, 0)
view.show
text = term.text_size
wait(0.1)
clear_screen
print("text " + text.width + "x" + text.height)
print("first")
print("second")
term.replace_line(0, "<color=#ff00ff>SECOND</color>")
print("third")
term.remove_lines(1)
term.scroll_lock(1)
term.scroll_lock(0)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: true,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);

        let samples = [
            ([0, 255, 0, 255], 320, 120),
            ([0, 0, 255, 255], 322, 120),
            ([255, 0, 0, 255], 324, 120),
            ([0, 0, 255, 255], 326, 120),
            ([255, 0, 0, 255], 320, 122),
            ([255, 0, 0, 255], 322, 122),
            ([0, 255, 0, 255], 324, 122),
            ([0, 0, 255, 255], 326, 122),
            ([0, 255, 0, 255], 324, 126),
        ];

        for (color, x, y) in samples {
            assert_eq!(pixel(&image, x, y), color, "scene pixel {x},{y}");
        }

        let rows: Vec<_> = measure_rows(&image)
            .into_iter()
            .filter(|row| row.left < 100)
            .collect();

        assert_eq!(rows.len(), 3, "third is removed; rows: {rows:?}");
        assert!(
            rows.iter().all(|row| row.top >= REGION_HEIGHT + BAR_HEIGHT),
            "text starts below the region and its bar; rows: {rows:?}"
        );
        assert!(rows[2].color[0] > 200, "replacement is magenta: {rows:?}");
        assert!(rows[2].color[2] > 200, "replacement is magenta: {rows:?}");
        assert!(rows[2].color[1] < 80, "replacement is magenta: {rows:?}");

        let output_text = harness.terminal.print_log.borrow().join("\n");

        assert!(
            output_text.contains(&format!(
                "text {WIDTH}x{}",
                HEIGHT - REGION_HEIGHT - BAR_HEIGHT
            )),
            "text_size is the window minus the region and its bar: {output_text}"
        );

        let frames = harness.terminal.game_frames.borrow();

        assert!(frames.iter().any(|frame| {
            frame.png.as_ref().is_some_and(|png| {
                let image = decode_png(&png.0);
                pixel(&image, 320, 120) == [0, 255, 0, 255]
            })
        }));
    });
}

#[test]
fn should_draw_every_object_kind_as_the_simulator_and_report_a_limit_failure_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, OBJECT_PROGRAM)]);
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
        assert!(output.contains("failure polygon"), "{output}");

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);
        let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
        let text = Area {
            x: 39,
            y: 39,
            width: 34,
            height: 15,
        };
        let difference = parity.compare(&image.rgba, image.width, text);
        let folder = parity.save("objects", &image.rgba, image.width);

        std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
            .expect("the screenshot writes");
        println!(
            "SCENE_PARITY differing {} of {}, {} outside the text, largest {}; images in {}",
            difference.count,
            difference.total,
            difference.outside_count,
            difference.largest,
            folder.display()
        );
        assert!(
            difference.outside_count * 100 <= difference.total,
            "{} of {} scene pixels differ outside the text; images in {}",
            difference.outside_count,
            difference.total,
            folder.display()
        );
        assert!(
            difference.count * 100 <= difference.total * 3,
            "{} of {} scene pixels differ; images in {}",
            difference.count,
            difference.total,
            folder.display()
        );
    });
}

const OBJECT_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
scene.palette(["00000000", "d03030", "30a0d0", "f0f0f0", "f0d030", "30d030"])
ball = scene.Image.create(4, 4, scene.encode([0, 1, 1, 0, 1, 3, 2, 1, 1, 2, 2, 1, 0, 1, 1, 0]))
atlas = scene.Image.create(4, 2, scene.encode([4, 4, 5, 5, 4, 2, 5, 3]))
view = scene.Scene.create(200, 40, 96, 64, 2, "102030")
view.add_sprite(ball, 4, 4)
wheel = view.add_sprite(ball, 30, 12, null, 2, 2)
wheel.rotate(45)
wheel.scale(2)
ghost = view.add_sprite(ball, 4, 20)
ghost.tint("ff000080")
ghost.scale(3, 2)
panel = view.add_rectangle(50, 4, 16, 10, "d03030", "f0f0f0", 1)
view.add_circle(78, 14, 8, "30a0d0")
ship = view.add_polygon([[0, -6], [5, 6], [-5, 6]], "f0d030", "30d030", 1)
ship.move(12, 48)
view.add_line(30, 30, 90, 36, "30d030", 2)
view.add_text("HI 42", 40, 40, 12, "ffffff")
view.add_tilemap(atlas, 2, 2, 3, 2, [1, 2, 0, 2, 1, 2], 74, 44)
hidden = view.add_rectangle(0, 0, 96, 64, "ffffff")
hidden.hide
cover = view.add_rectangle(60, 10, 8, 8, "30d030")
cover.set_order(-1)
view.show
points = []
for i in range(0, 64)
	points.push([cos(i * pi / 32.5) * 10, sin(i * pi / 32.5) * 10])
end for
view.add_polygon(points, "ffffff")
view.show
start = time
state = term.state
while (state == null or state.failure_count == 0) and time - start < 10
	wait(0.05)
	state = term.state
end while
if state != null and state.failure_count > 0 then print("failure " + state.failures[-1].kind)
wait(0.3)
"#;

#[test]
fn should_shade_tint_and_recolor_at_a_palette_switch_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
print("available " + greybel.init)
scene.palette(["ff0000", "000000"])
wall = scene.Image.create(1, 1, scene.encode([0]))
screen = scene.Image.create(4, 2, scene.encode([1, 1, 1, 1, 1, 1, 1, 1]))
screen.columns(wall, [[0, 0, 1, 0, 0, 0, 0], [1, 0, 1, 0, 0, 0, 64], [2, 0, 1, 0, 0, 0, 128], [3, 0, 1, 0, 0, 0, 255]])
screen.blit(wall, 0, 1, 4, 1, 0, 0, 1, 1, 128)
view = scene.Scene.create(100, 80, 4, 3, 4)
view.add_sprite(screen, 0, 0)
view.add_rectangle(0, 2, 4, 1, "ffffff").tint("00ff0080")
view.show
wait(0.3)
scene.palette(["0000ff", "000000"])
view.show
wait(0.3)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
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

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);
        let samples = [
            ([0, 0, 0, 255], 102, 82),
            ([0, 0, 64, 255], 106, 82),
            ([0, 0, 128, 255], 110, 82),
            ([0, 0, 255, 255], 114, 82),
            ([0, 0, 128, 255], 102, 86),
            ([0, 128, 0, 255], 102, 90),
        ];

        for (color, x, y) in samples {
            assert_eq!(pixel(&image, x, y), color, "scene pixel {x},{y}");
        }
    });
}

#[test]
fn should_draw_spans_and_lines_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
print("available " + greybel.init)
scene.palette(["ff0000", "00ff00", "0000ff", "ffff00", "ff00ff", "ffffff", "00000000"])
texture = scene.Image.create(3, 2, scene.encode([0, 1, 2, 3, 4, 5]))
screen = scene.Image.create(5, 8, scene.encode([6] * 40))
screen.spans(texture, [[0, 0, 3, -16384, 114688, 65536, 0, 255], [2, 2, 2, 0, 0, 65536, 0, 255]])
screen.spans(texture, [[1, 0, 5, 180224, -16384, 65536, -65536, 255], [3, 3, 9, 0, 0, 65536, 0, 255]])
screen.lines([[4, 4, 3, 7, 1]])
screen.lines([[0, 7, 4, 6, 2], [2, 5, 2, 5, 0]])
view = scene.Scene.create(100, 80, 5, 8, 4)
view.add_sprite(screen, 0, 0)
view.show
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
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

        assert_eq!(exit, Ok(Exit::Completion));

        let output_text = harness.terminal.print_log.borrow().join("\n");

        assert!(output_text.contains("available 1"), "{output_text}");

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);
        let samples = [
            ([255, 255, 255, 255], 0, 0),
            ([255, 255, 0, 255], 1, 0),
            ([255, 0, 255, 255], 2, 0),
            ([255, 0, 0, 255], 1, 1),
            ([0, 0, 255, 255], 3, 1),
            ([0, 255, 0, 255], 4, 3),
            ([0, 255, 0, 255], 4, 4),
            ([255, 0, 0, 255], 2, 5),
            ([0, 0, 255, 255], 3, 6),
            ([0, 0, 255, 255], 4, 6),
            ([0, 255, 0, 255], 3, 7),
            ([0, 0, 255, 255], 0, 7),
        ];

        for (color, x, y) in samples {
            let screen_x = 100 + x * 4;
            let screen_y = 80 + y * 4;

            assert_eq!(
                pixel(&image, screen_x, screen_y),
                color,
                "scene pixel {x},{y}"
            );
        }
    });
}

#[test]
fn should_keep_the_program_window_size_and_report_the_game_frames_of_command_prints() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
print("available " + greybel.init)
term.maximize
size = term.size
print("maximized " + (size.width > 640))
term.restore
term.resize(800, 400)
size = term.size
print("resized " + size.width + "x" + size.height)
view = scene.Scene.create(0, 0, 8, 8, 4)
box = view.add_rectangle(0, 0, 8, 8, "ff0000")
for frame in range(1, 10)
	box.tint(["ffffff", "00ff00"][frame % 2])
	view.show
	wait(0.2)
end for
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: WIDTH,
                height: HEIGHT,
                frames: true,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let output_text = harness.terminal.print_log.borrow().join("\n");

        assert!(output_text.contains("maximized 1"), "{output_text}");
        assert!(output_text.contains("resized 800x400"), "{output_text}");

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);

        assert_eq!((image.width, image.height), (800, 400));

        let frames = harness.terminal.game_frames.borrow();
        let scene_frames: Vec<_> = frames
            .iter()
            .filter(|frame| frame.show_count.is_some_and(|count| count > 0))
            .collect();

        assert!(
            scene_frames.len() >= 8 && scene_frames.iter().all(|frame| frame.png.is_some()),
            "every scene-only print has a game frame with an image: {scene_frames:?}"
        );
    });
}

#[test]
fn should_measure_terminal_extension_work_and_show_commands_per_game_frame() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
view = scene.Scene.create(0, 0, 8, 8, 1)
box = view.add_rectangle(0, 0, 8, 8, "ff0000")
view.show
view.show
wait(0.3)
box.move(1, 0)
view.show
view.show
view.show
wait(0.3)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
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

        assert_eq!(exit, Ok(Exit::Completion));

        let frames = harness.terminal.game_frames.borrow();
        let updates: Vec<_> = frames
            .iter()
            .filter(|frame| frame.command_character_count.is_some_and(|count| count > 0))
            .collect();
        let shows: Vec<u32> = updates
            .iter()
            .filter_map(|frame| frame.show_count)
            .collect();
        let times: Vec<u64> = updates
            .iter()
            .filter_map(|frame| frame.extension_microseconds)
            .collect();
        let characters: Vec<u32> = updates
            .iter()
            .filter_map(|frame| frame.command_character_count)
            .collect();

        assert!(updates.len() >= 2, "command updates: {updates:?}");
        assert_eq!(shows.iter().sum::<u32>(), 5, "updates: {updates:?}");
        assert!(shows.iter().any(|&count| count >= 2), "{updates:?}");
        assert_eq!(times.len(), updates.len(), "updates: {updates:?}");
        assert!(times.iter().all(|&time| time > 0), "updates: {updates:?}");
        assert_eq!(characters.len(), updates.len(), "updates: {updates:?}");
        println!("TERMINAL_EXTENSION_US={times:?}");
        println!("TERMINAL_EXTENSION_COMMAND_CHARS={characters:?}");
        println!("TERMINAL_EXTENSION_SHOWS={shows:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_scene_and_rich_text_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["ff0000", "00ff00", "0000ff"])
pixels = []
for i in range(0, 32767)
    pixels.push(i % 3)
end for
screen = scene.Image.create(256, 128, pixels)
view = scene.Scene.create(0, 0, 256, 128, 1)
view.add_sprite(screen, 0, 0)
for n in range(1, 10)
    screen.frame(pixels)
    view.show
    wait(0.05)
end for
view.destroy
texture = []
for i in range(0, 4095)
    texture.push(i % 3)
end for
wall = scene.Image.create(64, 64, texture)
columns = []
for x in range(0, 255)
    columns.push([x, 16, 96, x % 64, 0, 43690, 255])
end for
view = scene.Scene.create(0, 0, 256, 128, 1)
view.add_sprite(screen, 0, 0)
for n in range(1, 10)
    screen.columns(wall, columns)
    view.show
    wait(0.05)
end for
view.destroy
row = "<color=#ff0000>" + "█" * 128 + "</color>"
rows = []
for y in range(0, 63)
    rows.push(row)
end for
rich = rows.join("\n")
for n in range(1, 10)
    print(rich)
    wait(0.05)
end for
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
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

        assert_eq!(exit, Ok(Exit::Completion));

        let mut layouts: Vec<u64> = harness
            .terminal
            .game_frames
            .borrow()
            .iter()
            .filter(|frame| frame.character_count.is_some_and(|count| count > 5_000))
            .filter_map(|frame| frame.layout_microseconds)
            .collect();

        layouts.sort_unstable();
        assert_eq!(layouts.len(), 10, "rich-text samples: {layouts:?}");
        println!("RICH_TEXT_LAYOUT_US={layouts:?}");
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_the_change_of_a_still_image() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, STILL_CHANGE_PROGRAM)]);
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

        // The last nine updates of over 200 characters: the 20 fills of each change.
        let updates: Vec<(u32, u64)> = harness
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
            .filter(|(characters, _)| *characters > 200)
            .collect();

        assert!(updates.len() >= 9, "{updates:?}");

        let mut times: Vec<u64> = updates[updates.len() - 9..]
            .iter()
            .map(|(_, time)| *time)
            .collect();

        println!("STILL_CHANGE_UPDATES={updates:?}");
        times.sort_unstable();
        println!("STILL_CHANGE_HOOK_US={times:?}");
        println!("STILL_CHANGE_HOOK_MEDIAN_US={}", times[times.len() / 2]);
    });
}

/// The hook treats an image as static after 60 unchanged shows.
const STILL_CHANGE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["000000", "ff0000", "00ff00", "0000ff"])
picture = scene.Image.create(512, 256, scene.encode([1]) * 131072)
dot = scene.Image.create(1, 1, scene.encode([2]))
view = scene.Scene.create(0, 0, 640, 360, 1)
view.add_sprite(picture, 0, 0)
marker = view.add_sprite(dot, 0, 300)
view.show
for cycle in range(1, 9)
	for n in range(1, 60)
		marker.move(n, 300)
		view.show
		wait(0.02)
	end for
	for i in range(1, 20)
		picture.fill(i, cycle, 1, 1, cycle % 4)
	end for
	view.show
	wait(0.2)
end for
"#;

#[test]
#[ignore = "real-game performance measurement"]
fn measure_scene_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, SCENE_PROGRAM)]);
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

        let updates: Vec<(u32, u64)> = harness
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
        let start = updates
            .iter()
            .position(|(characters, _)| *characters > 2_000)
            .expect("the update creating the sprites")
            + 1;
        let without_motion = &updates[start..start + 50];
        let with_motion: Vec<&(u32, u64)> = updates[start + 50..]
            .iter()
            .filter(|(characters, _)| *characters > 2_000)
            .take(50)
            .collect();

        assert!(
            without_motion
                .iter()
                .all(|(characters, _)| *characters < 100),
            "show-only frames: {without_motion:?}"
        );
        assert_eq!(with_motion.len(), 50, "frames: {updates:?}");

        for (name, phase) in [
            ("SHOW_ONLY", without_motion.iter().collect::<Vec<_>>()),
            ("MOVE_500", with_motion),
        ] {
            let mut times: Vec<u64> = phase.iter().map(|(_, time)| *time).collect();

            times.sort_unstable();
            println!("SCENE_500_SPRITES_{name}_US={times:?}");
            println!(
                "SCENE_500_SPRITES_{name}_MEDIAN_US={}",
                times[times.len() / 2]
            );
        }

        // The program's last 49 shows each redraw a 320 × 200 image, whose texture the hook uploads again.
        let mut blits: Vec<u64> = updates[updates.len() - 49..]
            .iter()
            .map(|(_, time)| *time)
            .collect();

        blits.sort_unstable();
        println!("SCENE_BLIT_50_HOOK_US={blits:?}");
        println!("SCENE_BLIT_50_HOOK_MEDIAN_US={}", blits[blits.len() / 2]);

        for line in output.lines().filter(|line| line.starts_with("SCENE_")) {
            println!("{line}");
        }
    });
}

const SCENE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["000000", "ff0000", "00ff00", "0000ff"])
ball = scene.Image.create(8, 8, scene.encode([1, 2, 3, 1, 2, 3, 1, 2] * 8))
view = scene.Scene.create(0, 0, 320, 200, 1)
sprites = []
for i in range(0, 499)
	sprites.push(view.add_sprite(ball, (i * 13) % 312, (i * 7) % 192))
end for
view.show
wait(0.5)
for n in range(1, 50)
	view.show
	wait(0.05)
end for
wait(0.5)
for n in range(1, 50)
	for i in range(0, 499)
		sprites[i].move((i * 13 + n) % 312, (i * 7 + n) % 192)
	end for
	view.show
	wait(0.05)
end for
wait(0.5)
view.destroy
median = function(samples)
	sorted = samples[:]
	sorted.sort
	return sorted[floor(sorted.len / 2)]
end function
view = scene.Scene.create(0, 0, 320, 200, 1)
sprites = []
for i in range(0, 49)
	sprites.push(view.add_sprite(ball, (i * 13) % 312, (i * 7) % 192))
end for
view.show
moves = []
for n in range(1, 50)
	start = time
	for i in range(0, 49)
		sprites[i].move((i * 13 + n) % 312, (i * 7 + n) % 192)
	end for
	view.show
	moves.push((time - start) * 1000000)
	wait(0.05)
end for
view.destroy
screen = scene.Image.create(320, 200, scene.encode([0] * 64000))
view = scene.Scene.create(0, 0, 320, 200, 1)
view.add_sprite(screen, 0, 0)
view.show
blits = []
for n in range(1, 50)
	start = time
	screen.fill(0, 0, 320, 200, 0)
	for i in range(0, 49)
		screen.blit(ball, (i * 13 + n) % 312, (i * 7 + n) % 192)
	end for
	view.show
	blits.push((time - start) * 1000000)
	wait(0.05)
end for
print("SCENE_MOVE_50_SPRITES_US " + median(moves) + " " + moves.join(","))
print("SCENE_BLIT_50_SPRITES_US " + median(blits) + " " + blits.join(","))
"#;

const SPAN_AND_LINE_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import codec from "greybel:termbase/terminal-extension"
greybel.init
scene.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
screen = scene.Image.create(320, 200, scene.encode([0] * 64000))
view = scene.Scene.create(0, 0, 320, 200, 1)
view.add_sprite(screen, 0, 0)
flat = []
for i in range(0, 31999)
    flat.push(i % 4)
end for
texture = scene.Image.create(320, 100, flat)
spans = []
for y in range(0, 158)
    spans.push([y % 100, 0, 319, 1310720 + y * 4096, -655360 - y * 2048, 65536 - y * 37, -2048 + y, 255])
end for
lines = []
for i in range(0, 299)
    lines.push([i % 320, (i * 17) % 200, (i * 7 + 50) % 320, (i * 11 + 30) % 200, i % 4])
end for
pixels = []
for i in range(0, 63999)
    pixels.push(0)
end for
pixel_text = scene.encode(pixels)

draw_spans = function()
    for n in range(1, 10)
        screen.spans(texture, spans)
        view.show
        wait(0.05)
    end for
end function

draw_blits = function()
    for n in range(1, 10)
        for y in range(0, 99)
            screen.blit(texture, 0, y, 320, 1, 0, y, 320, 1)
        end for
        view.show
        wait(0.05)
    end for
end function

draw_lines = function()
    for n in range(1, 10)
        screen.lines(lines)
        view.show
        wait(0.05)
    end for
end function

draw_frame = function()
    for n in range(1, 10)
        screen.frame(pixels)
        view.show
        wait(0.05)
    end for
end function

encode_spans = function()
    for n in range(1, 10)
        codec.encode_span_batch(1, 2, spans)
    end for
end function

encode_blits = function()
    for n in range(1, 1000)
        codec.encode_blit(1, 2, 10, -20, 64, 64, 0, 0, 64, 64, 12)
    end for
end function

draw_frame_text = function()
    for n in range(1, 10)
        screen.frame(pixel_text)
        view.show
        wait(0.05)
    end for
end function

print_texts = function()
    for n in range(1, 10)
        for i in range(1, 20)
            print("frame " + n + " line " + i, 1)
        end for
        wait(0.05)
    end for
end function

poll_keys = function()
    for n in range(1, 10)
        for i in range(1, 20)
            poll_input
        end for
        wait(0.05)
    end for
end function

draw_spans
encode_spans
draw_blits
encode_blits
draw_lines
draw_frame
draw_frame_text
greybel.init
print_texts
poll_keys
"#;

#[test]
#[ignore = "real-game performance measurement"]
fn measure_span_and_line_costs() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = SPAN_AND_LINE_PROGRAM;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_profile(port);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let functions = &profiles.last().expect("a game profile").functions;

        for name in [
            "draw_spans",
            "encode_spans",
            "draw_blits",
            "encode_blits",
            "draw_lines",
            "draw_frame",
            "draw_frame_text",
            "print_texts",
            "poll_keys",
        ] {
            let function = functions
                .iter()
                .find(|function| function.name == name)
                .unwrap_or_else(|| panic!("a profile for {name}: {functions:#?}"));

            assert_eq!(function.calls, 1, "{name}");

            let work = function.total_microseconds - function.wait_microseconds;

            println!("{}_US_PER_FRAME={}", name.to_uppercase(), work / 10);
        }
    });
}

/// `greybel.init` sends its request as a `user_input` prompt, which the hook responds to.
#[test]
fn should_profile_the_requests_of_user_input_as_waiting_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "#import greybel from \"greybel:util\"\nprint(greybel.init)\n";
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_profile(port);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let profiles = harness.profiles.borrow();
        let functions = &profiles.last().expect("a game profile").functions;
        let input = functions
            .iter()
            .find(|function| function.name == "native user_input")
            .unwrap_or_else(|| panic!("a profile for user_input: {functions:#?}"));

        assert_eq!(input.calls, 1, "{input:#?}");
        assert!(input.wait_microseconds > 0, "{input:#?}");
        assert!(
            input.self_microseconds < input.wait_microseconds,
            "{input:#?}"
        );
    });
}

const HOT_PATH_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import { extension } from "greybel:extension"
greybel.init
scene.palette(["ff0000", "00ff00", "0000ff", "ffff00"])
view = scene.Image.create(320, 200, scene.encode([0] * 64000))
texture = scene.Image.create(64, 64, scene.encode([1] * 4096))
greybel.flush
spans = []
for y in range(0, 158)
	spans.push([y % 100, 0, 319, 1310720 + y * 4096, -655360 - y * 2048, 65536 - y * 37, -2048 + y, 255])
end for
median = function(samples)
	sorted = samples[:]
	sorted.sort
	return sorted[floor(sorted.len / 2)]
end function
measure_empty = function(count)
	start = time
	for i in range(1, count)
	end for
	return time - start
end function
blits = []
span_frames = []
for sample in range(1, 15)
	empty = measure_empty(5000)
	start = time
	for i in range(1, 5000)
		view.blit(texture, 10, 20, 64, 64, 0, 0, 64, 64, 12)
	end for
	blits.push((time - start - empty) * 1000000 / 5000)
	extension.queue.take_lines
	empty = measure_empty(100)
	start = time
	for i in range(1, 100)
		view.spans(texture, spans)
	end for
	span_frames.push((time - start - empty) * 1000000 / 100)
	extension.queue.take_lines
	wait(0.05)
end for
greybel.init
prints = []
polls = []
for sample in range(1, 15)
	empty = measure_empty(500)
	start = time
	for i in range(1, 500)
		print("line " + i, 1)
	end for
	prints.push((time - start - empty) * 1000000 / 500)
	wait(0.05)
	empty = measure_empty(2000)
	start = time
	for i in range(1, 2000)
		poll_input
	end for
	polls.push((time - start - empty) * 1000000 / 2000)
	wait(0.05)
end for
print("LIBRARY_BLIT_US " + median(blits) + " " + blits.join(","))
print("LIBRARY_SPAN_FRAME_US " + median(span_frames) + " " + span_frames.join(","))
print("LIBRARY_PRINT_US " + median(prints) + " " + prints.join(","))
print("LIBRARY_POLL_INPUT_US " + median(polls) + " " + polls.join(","))
"#;

#[test]
#[ignore = "real-game performance measurement"]
fn measure_library_hot_paths() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, HOT_PATH_PROGRAM)]);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");

        let lines: Vec<&str> = output
            .lines()
            .filter(|line| line.starts_with("LIBRARY_"))
            .collect();

        assert_eq!(lines.len(), 4, "{output}");

        for line in lines {
            println!("{line}");
        }
    });
}

#[test]
fn should_show_a_scene_text_with_a_line_break_as_two_lines_as_the_simulator_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, LINE_BREAK_PROGRAM)]);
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
        assert!(output.contains("failures 0"), "{output}");

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: WIDTH,
                height: HEIGHT,
            })
            .await
            .expect("a game screenshot");
        let image = decode_png(&screenshot.png.0);
        let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
        let game_rows = SceneParity::find_rows(
            &parity.read_scene(&image.rgba, image.width),
            parity.width,
            SceneParity::is_white,
        );
        let simulator_rows = parity.find_white_rows();
        let difference = parity.compare(&image.rgba, image.width, NO_AREA);
        let folder = parity.save("line-break", &image.rgba, image.width);

        std::fs::write(folder.join("screenshot.png"), &screenshot.png.0)
            .expect("the screenshot writes");
        println!(
            "LINE_BREAK_PARITY rows {game_rows:?} in the game, {simulator_rows:?} in the simulator; differing {} of {}, largest {}; images in {}",
            difference.count,
            difference.total,
            difference.largest,
            folder.display()
        );

        assert_eq!(
            game_rows.len(),
            2,
            "two text lines in the game: {game_rows:?}"
        );
        assert_eq!(simulator_rows.len(), 2, "{simulator_rows:?}");

        for (game, simulator) in game_rows.iter().zip(&simulator_rows) {
            assert!(
                game.0.abs_diff(simulator.0) <= 1 && game.1.abs_diff(simulator.1) <= 1,
                "text rows {game_rows:?} in the game, {simulator_rows:?} in the simulator"
            );
        }

        assert!(
            difference.count * 100 <= difference.total,
            "{} of {} scene pixels differ; images in {}",
            difference.count,
            difference.total,
            folder.display()
        );
    });
}

const NO_AREA: Area = Area {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};

const LINE_BREAK_PROGRAM: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
if not greybel.init then exit("no extension")
view = scene.Scene.create(0, 0, 160, 60, 3, "203060")
view.add_rectangle(10, 30, 40, 20, "f0d020")
view.add_text("FIRST" + char(10) + "SECOND", 4, 4, 10, "ffffff")
view.show
wait(0.5)
print("failures " + term.state.failure_count)
"#;
