use std::path::Path;
use std::time::Duration;

use greybel_terminal_extension::{Area, Command, CommandBatch, Point};
use greyhack_terminal_text::RgbaImage;

use super::key_capture::{close, connect, run, wait_for_title};
use super::parity::{decode_png, pixel};
use crate::support::editor::{
    AssetSettings, CaptureGameTerminal, Environment, Exit, GameCapture, Launch, PackEntry,
    PackSettings,
};
use crate::support::game::{run_game_capture_test, run_game_image_test};
use crate::support::pack_program::PackProgram;
use crate::support::scene_parity::SceneParity;
use crate::support::{Harness, MAIN, create_mock_launch};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const GAME_TIME: Duration = Duration::from_secs(600);
const DOOM_PNG_FOLDER: &str = "GREYBEL_DOOM_PNG_FOLDER";
const DOOM_TEXT_FOLDER: &str = "GREYBEL_DOOM_TEXT_FOLDER";
const NO_TEXT: Area = Area {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};

#[test]
fn should_apply_a_transaction_larger_than_one_terminal_update() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
transaction = greybel.Transaction.create
transaction.begin
scene.palette(["ff0000", "00ff00", "0000ff"])
images = []
for id in range(1, 3)
	images.push(scene.Image.create(200, 200, scene.encode([id - 1] * 40000)))
end for
view = scene.Scene.create(0, 0, 8, 8, 2)
view.add_sprite(images[2], 0, 0, [0, 0, 8, 8])
view.show
result = transaction.commit
print("applied " + result.is_applied + " " + result.arrival_count + "/" + result.command_count + " " + result.reason)
wait(0.5)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(port, false, Some(create_capture()));
        let exit = harness.wait_on_io(launch, GAME_TIME).await;
        let image = capture(&mut harness).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert!(output.contains("applied 1 7/7 "), "{output}");
        assert_eq!(pixel(&image, 4, 4), [0, 0, 255, 255]);
    });
}

#[test]
fn should_report_a_cut_transaction_as_incomplete_and_draw_nothing() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
// Printed natively, the text joins the update of the command line before it, which Grey Hack then cuts. The hook
// sends the pending prints after each 10 ms of the program, so the text is ready before the flush, and the wait starts
// that time anew.
native_print = @print
greybel.init
text = "x" * 159990
wait(0.05)
transaction = greybel.Transaction.create
transaction.begin
scene.palette(["ff0000"])
view = scene.Scene.create(0, 0, 8, 8, 2)
view.add_rectangle(0, 0, 8, 8, "ff0000")
greybel.flush
native_print(text)
view.show
result = transaction.commit
clear_screen
print("applied " + result.is_applied + " " + result.reason)
wait(0.5)
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(port, false, Some(create_capture()));
        let exit = harness.wait_on_io(launch, GAME_TIME).await;
        let image = capture(&mut harness).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion));
        assert!(
            output.contains("applied 0 incomplete: 1 of 4 commands arrived")
                || output.contains("applied 0 incomplete: 0 of 4 commands arrived"),
            "{}",
            &output[output.len().saturating_sub(400)..]
        );
        assert_ne!(pixel(&image, 4, 4), [255, 0, 0, 255]);
    });
}

#[test]
fn should_return_player_keys_pressed_during_a_transaction() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        assert_eq!(read_transaction_keys(port).await, "done;1;ab");
    });
}

async fn read_transaction_keys(port: u16) -> String {
    let client = connect(port).await;
    let pid = run(
        &client,
        r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
greybel.init
transaction = greybel.Transaction.create
transaction.begin
scene.palette(["ff0000"])
greybel.flush
term.title("open")
wait(0.5)
result = transaction.commit
term.title("after")
keys = ""
start = time
while time - start < 4
	key = poll_input
	if key != "" and (keys.len == 0 or keys[-1] != key) then keys = keys + key
	wait(0.05)
end while
term.title("done;" + result.is_applied + ";" + keys)
while true
	wait(1)
end while
"#,
    )
    .await;

    wait_for_title(&client, pid, "open").await;
    client
        .press_player_terminal_key(pid, "a")
        .await
        .expect("the key during the transaction is pressed");
    wait_for_title(&client, pid, "after").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    client
        .press_player_terminal_key(pid, "b")
        .await
        .expect("the key after the transaction is pressed");

    let reply = wait_for_title(&client, pid, "done;").await;

    close(&client, pid).await;
    client.shutdown();

    reply.title
}

#[test]
fn should_upload_and_draw_a_packed_texture_set() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/greybel-pack-{}", std::process::id());
        let module = "// Generated by greybel pack from build.pack \"art.pak\"\n".to_owned();
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import art from "art.src"
greybel.init
scene.palette(["ff0000", "00ff00", "0000ff", "00000000"])
result = greybel.upload(art)
view = scene.Scene.create(0, 0, 8, 8, 2, "0000ff")
view.add_sprite(art.IMAGES["art/a.png"], 0, 0).scale(2, 8)
view.add_sprite(art.IMAGES["art/b.png"], 4, 0).scale(4, 8)
view.show
print("applied " + result.is_applied + " " + result.arrival_count + " " + result.reason)
wait(0.5)
"#;
        let mut harness = Harness::with_binary_files(
            &[
                (MAIN, source),
                ("file:///project/art.src", module.as_str()),
                (
                    "file:///project/palette.txt",
                    "ff0000 00ff00 0000ff 00000000",
                ),
            ],
            &[
                (
                    "file:///project/art/a.png",
                    PackProgram::create_png(2, 1, &[[255, 0, 0, 255], [0, 255, 0, 255]]),
                ),
                (
                    "file:///project/art/b.png",
                    PackProgram::create_png(1, 1, &[[0, 0, 0, 0]]),
                ),
            ],
        );
        let launch = harness.send_launch(&Launch {
            root: Some("file:///project".into()),
            environment: Environment::Game { port },
            game_capture: Some(create_capture()),
            pack: Some(PackSettings {
                ingame_folder: folder.clone(),
                entries: vec![PackEntry {
                    files: vec!["art/*.png".to_owned()],
                    palette: "palette.txt".to_owned(),
                    output: "art.pak".to_owned(),
                    module: "art.src".to_owned(),
                    level: 9,
                }],
            }),
            variables: [("ASSET_FOLDER".to_owned(), format!("{folder}/"))].into(),
            ..create_mock_launch(false, false)
        });
        let exit = harness.wait_on_io(launch, GAME_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");
        let logs: Vec<String> = harness
            .logs
            .borrow()
            .iter()
            .map(|log| log.text.clone())
            .collect();

        assert_eq!(exit, Ok(Exit::Completion), "{output} {logs:?}");
        assert!(output.contains("applied 1 2 "), "{output}");

        let image = capture(&mut harness).await;

        assert_eq!(pixel(&image, 1, 1), [255, 0, 0, 255]);
        assert_eq!(pixel(&image, 5, 1), [0, 255, 0, 255]);
        assert_eq!(
            pixel(&image, 9, 1),
            [0, 0, 255, 255],
            "transparent image pixel"
        );
    });
}

#[test]
fn should_upload_two_packs_after_a_created_image_as_the_simulator() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/greybel-two-packs-{}", std::process::id());
        let mut harness = Harness::with_binary_files(
            &PackProgram::create_text_files(),
            &PackProgram::create_images(),
        );
        let launch = harness.send_launch(&Launch {
            root: Some("file:///project".into()),
            environment: Environment::Game { port },
            game_capture: Some(create_capture()),
            pack: Some(PackProgram::create_settings(&folder)),
            variables: PackProgram::create_variables(&folder),
            ..create_mock_launch(false, false)
        });
        let exit = harness.wait_on_io(launch, GAME_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert!(output.contains("ids 1 2 4\napplied 1 1"), "{output}");

        let image = capture(&mut harness).await;
        let parity = SceneParity::replay(&harness.terminal.print_log.borrow());
        let row: Vec<[u8; 3]> = parity
            .pixels
            .iter()
            .map(|pixel| [pixel.r, pixel.g, pixel.b])
            .collect();
        let difference = parity.compare(&image.rgba, image.width, NO_TEXT);
        let folder = parity.save("two-packs", &image.rgba, image.width);

        assert!(
            difference.count * 100 <= difference.total * 3,
            "{} of {} scene pixels differ; images in {}",
            difference.count,
            difference.total,
            folder.display()
        );
        assert_eq!(row, PackProgram::ROW, "{output}");
    });
}

#[test]
fn should_draw_a_changed_packed_image_on_the_next_run() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/greybel-repack-{}", std::process::id());
        let module = "// Generated by greybel pack from build.pack \"art.pak\"\n".to_owned();
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import art from "art.src"
greybel.init
scene.palette(["ff0000", "0000ff"])
result = greybel.upload(art)
view = scene.Scene.create(0, 0, 8, 8, 2, "000000")
view.add_sprite(art.IMAGES["art/a.png"], 0, 0).scale(8, 8)
view.show
print("applied " + result.is_applied)
wait(0.5)
"#;

        for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            let mut harness = Harness::with_binary_files(
                &[
                    (MAIN, source),
                    ("file:///project/art.src", module.as_str()),
                    ("file:///project/palette.txt", "ff0000 0000ff"),
                ],
                &[(
                    "file:///project/art/a.png",
                    PackProgram::create_png(1, 1, &[color]),
                )],
            );
            let launch = harness.send_launch(&Launch {
                root: Some("file:///project".into()),
                environment: Environment::Game { port },
                game_capture: Some(create_capture()),
                pack: Some(PackSettings {
                    ingame_folder: folder.clone(),
                    entries: vec![PackEntry {
                        files: vec!["art/*.png".to_owned()],
                        palette: "palette.txt".to_owned(),
                        output: "art.pak".to_owned(),
                        module: "art.src".to_owned(),
                        level: 9,
                    }],
                }),
                variables: [("ASSET_FOLDER".to_owned(), format!("{folder}/"))].into(),
                ..create_mock_launch(false, false)
            });
            let exit = harness.wait_on_io(launch, GAME_TIME).await;
            let output = harness.terminal.print_log.borrow().join("\n");

            assert_eq!(exit, Ok(Exit::Completion), "{output}");
            assert!(output.contains("applied 1"), "{output}");

            let image = capture(&mut harness).await;

            assert_eq!(pixel(&image, 4, 4), color);
        }
    });
}

#[test]
#[ignore = "real-game performance measurement"]
fn measure_transaction_round_trip() {
    run_game_test(|port| async move {
        let source = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
pixels = scene.encode([0] * 4096)
transaction = greybel.Transaction.create
measure = function(pause)
	samples = []
	for i in range(1, 8)
		if pause then wait(0.3)
		transaction.begin
		scene.palette(["ff0000"])
		scene.Image.create(64, 64, pixels)
		commit_start = time
		transaction.commit
		samples.push(round((time - commit_start) * 1000))
	end for
	return samples.join(",")
end function
greybel.init
print("commit " + measure(0))
print("commit paused " + measure(1))
"#;
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game(port, false);
        let exit = harness.wait_on_io(launch, GAME_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        for line in output.lines().filter(|line| line.starts_with("commit ")) {
            println!("TRANSACTION_COMMIT_TO_RESULT_MS {line}");
        }
    });
}

#[test]
#[ignore = "real-game performance measurement of Doom 31's pictures"]
fn measure_doom_texture_uploads() {
    let png_folder =
        std::env::var(DOOM_PNG_FOLDER).expect("GREYBEL_DOOM_PNG_FOLDER names the PNG folder");
    let text_folder = std::env::var(DOOM_TEXT_FOLDER)
        .expect("GREYBEL_DOOM_TEXT_FOLDER names Doom 31's assets/gfx");

    run_game_test(|port| async move {
        let palette = std::fs::read_to_string(Path::new(&png_folder).join("palette.txt"))
            .expect("the palette");
        let mut binary_files = Vec::new();

        for entry in std::fs::read_dir(Path::new(&png_folder).join("gfx")).expect("the PNG folder")
        {
            let path = entry.expect("a PNG").path();

            binary_files.push((
                format!(
                    "file:///project/gfx/{}",
                    path.file_name().expect("a name").to_string_lossy()
                ),
                std::fs::read(&path).expect("a PNG"),
            ));
        }

        let mut text_files = Vec::new();
        let mut image_line_characters = 0;

        for entry in std::fs::read_dir(&text_folder).expect("the text folder") {
            let path = entry.expect("a text file").path();
            let name = path
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();

            if name == "pal.txt" || name == "index.txt" {
                continue;
            }

            let text = std::fs::read_to_string(&path).expect("a text file");

            image_line_characters += count_image_line_characters(&text);
            text_files.push((format!("file:///project/text/{name}"), text));
        }

        println!("DOOM_GFX_IMAGE_CHARACTERS {image_line_characters}");

        let doom_colors = std::fs::read_to_string(Path::new(&text_folder).join("pal.txt"))
            .expect("Doom's palette")
            .lines()
            .next()
            .expect("a palette line")
            .split_whitespace()
            .map(|color| format!("\"{color}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let baseline = format!(
            r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
scene.palette([{doom_colors}, "00000000"])
computer = get_shell.host_computer
folder = computer.File("/root/doom-text/text")
start = time
transaction = greybel.Transaction.create
transaction.begin
for file in folder.get_files
	lines = file.get_content.split(char(10))
	for i in range(0, lines.len - 2, 2)
		head = lines[i].split(" ")
		if head.len < 3 then continue
		scene.Image.create(head[1].to_int, head[2].to_int, lines[i + 1])
	end for
end for
greybel.flush
result = transaction.commit
print("Image.create applied " + result.is_applied + " " + result.arrival_count + " seconds " + (time - start))
"#
        );
        let mut files: Vec<(String, String)> = text_files.clone();

        files.push((MAIN.to_owned(), baseline));

        let file_refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(uri, text)| (uri.as_str(), text.as_str()))
            .collect();
        let mut harness = Harness::new(&file_refs);
        let launch = harness.send_launch(&Launch {
            root: Some("file:///project".into()),
            environment: Environment::Game { port },
            assets: Some(AssetSettings {
                files: vec!["text/*.txt".to_owned()],
                exclude: Vec::new(),
                ingame_folder: "/root/doom-text".to_owned(),
                bundle_module: None,
            }),
            ..create_mock_launch(false, false)
        });
        let exit = harness.wait_on_io(launch, GAME_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        println!(
            "DOOM_GFX_IMAGE {}",
            output
                .lines()
                .find(|line| line.starts_with("Image.create"))
                .unwrap_or(&output)
        );

        for level in [0, 6, 9] {
            let folder = format!("/root/doom-pack-{level}");
            let program = format!(
                r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import doom from "doom.src"
computer = get_shell.host_computer
files = []
name = "doom.pak"
number = 1
while computer.File("{folder}/" + name) != null
	files.push("{folder}/" + name)
	number = number + 1
	name = "doom." + number + ".pak"
end while
characters = 0
for path in files
	characters = characters + computer.File(path).get_content.len
end for
scene.palette(computer.File("{folder}/palette.txt").get_content.trim.split(" "))
start = time
result = greybel.upload(doom)
print("level {level} files " + files.len + " characters " + characters + " applied " + result.is_applied + " " + result.arrival_count + " seconds " + (time - start))
"#
            );
            let mut harness = Harness::with_binary_files(
                &[
                    (MAIN, program.as_str()),
                    ("file:///project/palette.txt", palette.as_str()),
                    ("file:///project/doom.src", "// Generated by greybel pack\n"),
                ],
                &binary_files
                    .iter()
                    .map(|(uri, bytes)| (uri.as_str(), bytes.clone()))
                    .collect::<Vec<_>>(),
            );
            let launch = harness.send_launch(&Launch {
                root: Some("file:///project".into()),
                environment: Environment::Game { port },
                assets: Some(AssetSettings {
                    files: vec!["palette.txt".to_owned()],
                    exclude: Vec::new(),
                    ingame_folder: folder.clone(),
                    bundle_module: None,
                }),
                pack: Some(PackSettings {
                    ingame_folder: folder.clone(),
                    entries: vec![PackEntry {
                        files: vec!["gfx/*.png".to_owned()],
                        palette: "palette.txt".to_owned(),
                        output: "doom.pak".to_owned(),
                        module: "doom.src".to_owned(),
                        level,
                    }],
                }),
                ..create_mock_launch(false, false)
            });
            let exit = harness.wait_on_io(launch, GAME_TIME).await;
            let output = harness.terminal.print_log.borrow().join("\n");

            assert_eq!(exit, Ok(Exit::Completion), "{output}");
            println!(
                "DOOM_PACK {}",
                output
                    .lines()
                    .find(|line| line.starts_with("level "))
                    .unwrap_or(&output)
            );
        }
    });
}

fn run_game_test<F: Future<Output = ()>>(test: impl FnOnce(u16) -> F) {
    crate::support::game::run_game_test(env!("CARGO_TARGET_TMPDIR"), test);
}

fn create_capture() -> GameCapture {
    GameCapture {
        width: WIDTH,
        height: HEIGHT,
        frames: false,
    }
}

async fn capture(harness: &mut Harness) -> RgbaImage {
    let screenshot = harness
        .request_on_io(&CaptureGameTerminal {
            width: WIDTH,
            height: HEIGHT,
        })
        .await
        .expect("a game screenshot");

    decode_png(&screenshot.png.0)
}

fn count_image_line_characters(text: &str) -> usize {
    let lines: Vec<&str> = text.split('\n').collect();

    lines
        .chunks(2)
        .filter_map(|pair| {
            let [head, pixels] = pair else {
                return None;
            };
            let fields: Vec<&str> = head.split(' ').collect();
            let width = fields.get(1)?.parse().ok()?;
            let height = fields.get(2)?.parse().ok()?;

            Some(
                CommandBatch::write_commands(&[Command::Image {
                    image: 1,
                    width,
                    height,
                    has_pivot: false,
                    pivot: Point { x: 0.0, y: 0.0 },
                    pixels: pixels.chars().map(|unit| unit as u16 - 0x4000).collect(),
                }])
                .encode_utf16()
                .count(),
            )
        })
        .sum()
}
