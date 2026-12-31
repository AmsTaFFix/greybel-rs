use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greyhack_terminal_text::RgbaImage;
use serde_json::json;

use crate::support::Client;
use crate::support::code::{
    SPRITE_MOTION_CODE, create_project_from_files, create_sprite_pack_project,
};
use crate::support::example::{DOOM, read_all_cases};
use crate::support::game::{
    SCENE_FRAME_CODE, TEXT_FRAME_CODE, count_game_frame_images, run_with_game,
    run_with_game_frame_interval, run_with_game_window_cover, run_with_visible_game,
};
use crate::support::import::ImportProject;
use crate::support::run::{
    KEY_LOG_CODE, assert_key_capture_log, assert_single_key_log, create_key_overlap_schedule,
    read_key_clock_start, read_key_lines,
};
use crate::support::setup::FakeGame;

const COVER_NOTE: &str = "Grey Hack's window was covered for ";

const SIZE_CODE: &str = "#import greybel from \"greybel:util\"\n#import term from \"greybel:terminal\"\ngreybel.init\nsize \
                         = term.size\ntext = term.text_size\nprint(\"size \" + size.width + \"x\" + size.height + \" text \" \
                         + text.width + \"x\" + text.height)";

const MISSING_LINE_CODE: &str = r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import { extension, create_line } from "greybel:extension"
#import codec from "greybel:termbase/terminal-extension"
native_print = @print
native_clear_screen = @clear_screen
greybel.init
command = codec.encode_scroll_lock(1)
native_print(create_line(extension.queue.take_sequence, [command[0]], [command[1]]))
native_clear_screen
term.scroll_lock(0)
greybel.flush
for attempt in range(1, 40)
	state = term.state
	if state.missing_line_count > 0 then break
	wait(0.05)
end for
print("missing " + state.missing_line_count + " failures " + state.failure_count)
"#;

const KEY_PROBE_CODE: &str = r#"#import greybel from "greybel:util"
greybel.init
print("ready")
last = ""
t0 = time
while time - t0 < 6
	k = greybel.active_keys.join("+")
	h = []
	for p in greybel.key_history
		h.push(p.key)
	end for
	if k != last or h.len then
		print(round((time - t0) * 100) / 100 + " active=" + k + " presses=" + h.join(","))
		last = k
	end if
	wait(0.03)
end while
"#;

const SCENE_KEY_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["000000", "ff0000"])
sc = scene.Scene.create(0, 0, 200, 100, 1, "000000")
sc.add_rectangle(10, 10, 50, 50, "ff0000")
sc.show
got = 0
t0 = time
while time - t0 < 4
	greybel.update
	if greybel.active_keys.len > 0 then got = got + 1
	sc.show
	wait(0.05)
end while
print("frames with keys: " + got)"#;

const SCENE_INIT_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
r = greybel.init
s = scene.Scene.create(0, 0, 200, 100, 2, "ff0000")
s.show
wait(1)
print "init " + r"#;

const SCENE_KEY_PROBE_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
view = scene.Scene.create(0, 0, 200, 100, 1, "000000")
view.show
log = []
last = ""
t0 = time
while time - t0 < 6
	k = greybel.active_keys.join("+")
	h = []
	for p in greybel.key_history
		h.push(p.key)
	end for
	if k != last or h.len then
		log.push(round((time - t0) * 100) / 100 + " active=" + k + " presses=" + h.join(","))
		last = k
	end if
	view.show
	wait(0.02)
end while
print(log.join(char(10)))"#;

const STALE_FRAME_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["000000", "d03030", "3050d0"])
red = scene.Image.create(8, 8, [1] * 64)
blue = scene.Image.create(8, 8, [2] * 64)
view = scene.Scene.create(0, 0, 160, 60, 4, "000000")
s = view.add_sprite(red, 10, 20)
for i in range(1, 30)
	s.move(10 + i * 2, 20)
	view.show
	wait(0.03)
end for
print("now blue")
s.set_image(blue)
s.move(100, 20)
view.show
wait(2)"#;

/// The probe's key, its press and its release in seconds after "ready".
const PROBE_KEYS: [(&str, f64, f64); 3] = [
    ("w", 0.5, 2.0),
    ("RightArrow", 2.5, 3.5),
    ("LeftArrow", 4.0, 5.0),
];

#[test]
fn should_report_that_the_hook_of_the_harness_game_is_another_installation() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);

    run_with_game(|options| async move {
        let port = options.port;
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call("doctor", json!({ "game": game.path().to_string_lossy() }))
            .await;
        let report: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let connection = report["checks"]
            .as_array()
            .and_then(|checks| checks.iter().find(|check| check["id"] == "hook-connection"))
            .expect("the hook-connection check");

        assert!(!is_error, "{text}");
        assert_eq!(connection["state"], "warning", "{text}");
        assert!(
            connection["detail"].as_str().is_some_and(|detail| detail.starts_with(&format!(
                "The message hook responds on port {port} (this MCP server's `--port`) in Grey Hack "
            )) && detail.contains("the game that responds is another installation")),
            "{text}"
        );
        assert!(report["terminalAreaText"].is_string(), "{text}");
    });
}

#[test]
fn should_report_each_active_key_of_an_in_game_run_while_the_games_frames_are_slow() {
    run_with_game_frame_interval(Duration::from_secs(2), |options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": KEY_PROBE_CODE,
                    "in_game": true,
                    "keys_from": { "output": "ready" },
                    "keys": create_probe_keys(),
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_probe_keys(&text);
    });
}

#[test]
fn should_relay_active_keys_to_a_profiled_in_game_run_that_shows_a_scene_every_frame() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": SCENE_KEY_PROBE_CODE,
                    "in_game": true,
                    "keys_from": "first_output",
                    "keys": create_probe_keys(),
                    "performance": true,
                    "timeout_seconds": 40,
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_probe_keys(&text);
    });
}

#[test]
fn should_count_in_game_key_times_from_the_first_scene_frame() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": SCENE_KEY_CODE,
                    "in_game": true,
                    "timeout_seconds": 30,
                    "keys": [{ "key": "w", "at_seconds": 0.5, "duration_seconds": 1 }],
                    "keys_from": "first_output",
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("frames with keys: "), "{text}");
        assert!(!text.contains("frames with keys: 0"), "{text}");
        assert!(!text.contains("No key was sent"), "{text}");
    });
}

/// Grey Hack doesn't report which `poll_input` calls read the keyboard, so an in-game run lists when each key was
/// sent rather than poll numbers that would count the runtime's sends.
#[test]
fn should_list_the_keys_sent_to_an_in_game_run_by_their_poll_input_names() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(\"ready\")\nseen = []\nt = time\nwhile time - t < 3\n  k = poll_input\n  if k != \"\" and seen.indexOf(k) == null then seen.push(k)\n  wait(0.02)\nend while\nprint(\"read \" + seen.join(\",\"))",
                    "in_game": true,
                    "timeout_seconds": 30,
                    "keys_from": { "output": "ready" },
                    "keys": [
                        { "key": "w", "at_seconds": 0.3, "duration_seconds": 1 },
                        { "key": "LeftArrow", "at_seconds": 1.8, "duration_seconds": 0.5 }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("read w,LeftArrow"), "{text}");
        assert!(
            text.contains(
                "Keys sent to Grey Hack, in seconds since the program started (`keys` count from the output \
                 \"ready\", which came at "
            ),
            "{text}"
        );
        assert!(text.contains(" s):\n  \"w\" from "), "{text}");
        assert!(text.contains("\n  \"LeftArrow\" from "), "{text}");
        assert!(!text.contains("Keys read by the program"), "{text}");
        assert!(!text.contains(", poll"), "{text}");
    });
}

#[test]
fn should_list_the_keys_sent_to_grey_hack_on_the_clock_of_the_frames() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let code = "start = time\nwait(1)\nprint(\"ready at \" + round(time - start, 3))\nread = -1\nn = 0\nwhile n \
                    < 100\n  n = n + 1\n  k = poll_input\n  if k != \"\" and read < 0 then read = time - start\n  \
                    print(\"iteration \" + n, true)\n  wait(0.02)\nend while\nprint(\"read at \" + round(read, 3))";
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "in_game": true,
                    "timeout_seconds": 30,
                    "keys": [{ "key": "d", "at_seconds": 0.5 }],
                    "keys_from": { "output": "ready at" },
                }),
            )
            .await;
        let clock_start = read_key_clock_start(&text);
        let key_time: f64 = read_key_lines(&text)
            .first()
            .and_then(|line| {
                line.split(" at ")
                    .nth(1)
                    .or_else(|| line.split(" from ").nth(1))
            })
            .and_then(|tail| tail.split(" s").next())
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or_else(|| panic!("a key time: {text}"));
        let read_time: f64 = text
            .split("read at ")
            .nth(1)
            .and_then(|tail| tail.lines().next())
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or_else(|| panic!("the program's read time: {text}"));

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "Keys sent to Grey Hack, in seconds since the program started (`keys` count from the output \
                 \"ready at\", which came at "
            ),
            "{text}"
        );
        assert!((key_time - clock_start - 0.5).abs() < 0.15, "{text}");
        assert!((-0.05..0.5).contains(&(read_time - key_time)), "{text}");
    });
}

#[test]
fn should_run_an_in_game_case_without_the_terminal_extension_as_in_the_simulator() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let cases = json!([
            { "name": "extension", "contains": ["init 1"] },
            {
                "name": "vanilla",
                "features": [],
                "keys": [{ "key": "Enter" }],
                "keys_from": "first_output",
                "contains": ["]gb;", "init 0"],
            },
        ]);
        let (game, is_game_error) = client
            .call(
                "run_tests",
                json!({ "code": SCENE_INIT_CODE, "in_game": true, "cases": cases }),
            )
            .await;
        let (simulator, is_simulator_error) = client
            .call(
                "run_tests",
                json!({ "code": SCENE_INIT_CODE, "cases": cases }),
            )
            .await;

        assert!(!is_game_error, "{game}");
        assert!(game.starts_with("2 of 2 cases passed."), "{game}");
        assert!(!is_simulator_error, "{simulator}");
        assert!(simulator.starts_with("2 of 2 cases passed."), "{simulator}");
    });
}

#[test]
fn should_fail_an_in_game_case_of_any_exit_that_times_out() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"start\")\nwhile true\n  wait(0.5)\nend while",
                    "in_game": true,
                    "timeout_seconds": 3,
                    "cases": [{ "name": "hang", "expected_exit": "any", "contains": ["start"] }],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with(
                "0 of 1 cases passed.\n\nFAIL 1 \"hang\"\n  The program was terminated after 3 seconds."
            ),
            "{text}"
        );
    });
}

#[test]
fn should_lay_out_an_in_game_terminal_at_the_window_size() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (size_run, is_size_run_error) = client
            .call(
                "run",
                json!({
                    "code": SIZE_CODE,
                    "in_game": true,
                    "window_width": 1400,
                    "window_height": 700,
                    "report": true,
                }),
            )
            .await;
        let (default, is_default_error) = client
            .call("run", json!({ "code": SIZE_CODE, "in_game": true }))
            .await;
        let (cases, is_cases_error) = client
            .call(
                "run_tests",
                json!({
                    "code": SIZE_CODE,
                    "in_game": true,
                    "window_width": 1200,
                    "cases": [
                        { "contains": ["size 1200x600 text 1200x600"] },
                        { "window_width": 800, "contains": ["size 800x600 text 800x600"] },
                    ],
                }),
            )
            .await;

        assert!(!is_size_run_error, "{size_run}");
        assert!(
            size_run.contains("size 1400x700 text 1400x700"),
            "{size_run}"
        );
        assert!(
            size_run.contains("Report laid out in Grey Hack's terminal of 1400 × 700 px"),
            "{size_run}"
        );
        assert!(!is_default_error, "{default}");
        assert!(default.contains("size 1000x600 text 1000x600"), "{default}");
        assert!(!is_cases_error, "{cases}");
        assert!(cases.starts_with("2 of 2 cases passed."), "{cases}");
    });
}

/// The pack's `Image` commands follow an `ImageOffset`, so its second image is image 3, not the program's image 1.
#[test]
fn should_show_only_the_printed_text_of_an_in_game_run_that_uploads_a_pack() {
    let project = create_sprite_pack_project("game-pack-sprite")
        .display()
        .to_string();

    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "project": project,
                    "in_game": true,
                    "commands": true,
                    "timeout_seconds": 60,
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("\nTerminal:\nfailures: 0\n\n\nTerminal-extension commands: "),
            "{text}"
        );
        assert!(
            text.contains(
                "\n- image_offset first: 2\n- image image=2 width=1 height=1 pixels=[0]\n- image image=3 width=2 \
                 height=1 pixels=[1, 0]\n"
            ),
            "{text}"
        );
        assert!(text.contains("\n- sprite object: 1, image: 3, "), "{text}");
        assert!(!text.contains("terminal extension: "), "{text}");
        assert!(!text.contains("the MCP's model"), "{text}");
    });
}

#[test]
fn should_capture_frame_images_of_an_in_game_text_program_while_the_window_is_covered_and_after() {
    run_with_game_window_cover(|options, test_client| async move {
        let mut client = Client::connect(options).await;
        let request = json!({
            "code": TEXT_FRAME_CODE,
            "in_game": true,
            "frames": { "every_seconds": 0.5 },
        });
        let (window_cover, is_window_cover_error) = client.call("run", request.clone()).await;

        test_client
            .cover_window(false)
            .await
            .expect("the hook reports the window visible");

        let (visible, is_visible_error) = client.call("run", request).await;

        assert!(!is_window_cover_error, "{window_cover}");
        assert!(
            count_game_frame_images(&window_cover) >= 4,
            "{window_cover}"
        );
        assert!(window_cover.contains(COVER_NOTE), "{window_cover}");
        assert!(!is_visible_error, "{visible}");
        assert!(count_game_frame_images(&visible) >= 4, "{visible}");
        assert!(!visible.contains(COVER_NOTE), "{visible}");
    });
}

/// The hook only reports the cover: Unity still renders every frame, so Grey Hack's own end-of-frame waits, such as
/// a Terminal window's decipher, still resume.
#[test]
fn should_note_a_window_covered_during_an_in_game_run_while_unity_still_renders() {
    run_with_visible_game(|options, test_client| async move {
        let mut client = Client::connect(options).await;
        let run = client.call(
            "run",
            json!({
                "code": TEXT_FRAME_CODE,
                "in_game": true,
                "frames": { "every_seconds": 0.5 },
            }),
        );
        let cover = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            test_client
                .cover_window(true)
                .await
                .expect("the hook reports the window covered");

            tokio::time::sleep(Duration::from_millis(500)).await;

            test_client
                .query_hook()
                .await
                .expect("the hook's state")
                .render_frame_interval
        };
        let ((text, is_error), render_frame_interval) = tokio::join!(run, cover);

        test_client
            .cover_window(false)
            .await
            .expect("the hook reports the window visible");

        assert_eq!(
            render_frame_interval, 1,
            "Unity renders every frame while the window is covered"
        );
        assert!(!is_error, "{text}");
        assert!(text.contains(COVER_NOTE), "{text}");
        assert!(count_game_frame_images(&text) >= 4, "{text}");
    });
}

#[test]
fn should_capture_frame_images_of_an_in_game_scene_while_the_window_is_covered() {
    run_with_game_window_cover(|options, _| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": SCENE_FRAME_CODE,
                    "in_game": true,
                    "frames": { "every_seconds": 0.5 },
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(count_game_frame_images(&text) >= 4, "{text}");
    });
}

#[test]
fn should_list_the_changes_of_an_in_game_scene_animation_without_flicker() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": SPRITE_MOTION_CODE,
                    "in_game": true,
                    "frames": { "every_seconds": 0.25, "changes": true },
                    "images": "saved",
                    "terminal": "none",
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("Frames drawn by Grey Hack: "), "{text}");
        assert!(text.contains(" pixels changed ("), "{text}");
        assert!(!text.contains("flicker"), "{text}");
    });
}

#[test]
fn should_show_the_last_frame_at_the_times_after_it_whether_or_not_grey_hack_drew_its_image() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": STALE_FRAME_CODE,
                    "in_game": true,
                    "frames": { "at_seconds": [0.6, 1.6, 2.3, 2.8], "separate": true },
                    "terminal": "none",
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().expect("text");
        let header = text
            .lines()
            .find(|line| line.starts_with("Frames drawn by Grey Hack: "))
            .unwrap_or_default();
        let total = [(header, " of "), (text, "Grey Hack's screenshots cover ")]
            .into_iter()
            .find_map(|(line, before)| {
                let rest = line.split_once(before)?.1;
                let rest = if before == " of " {
                    rest
                } else {
                    rest.split_once(" of ")?.1
                };
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();

                digits.parse::<usize>().ok()
            })
            .expect("the frame count");
        let has_cell = header.contains(&format!(" #{total} "));
        let images: Vec<RgbaImage> = result["content"]
            .as_array()
            .expect("contents")
            .iter()
            .filter_map(|content| content["data"].as_str())
            .map(|data| {
                RgbaImage::decode_png(&STANDARD.decode(data).expect("base64")).expect("a PNG")
            })
            .collect();
        let no_image_note = text
            .lines()
            .find(|line| {
                line.ends_with(" no image: Grey Hack captured no screenshot of it.")
                    || line.ends_with(" no image: Grey Hack captured no screenshot of them.")
            })
            .unwrap_or_default();
        let count_pixels = |color: [u8; 3]| {
            images.last().map_or(0, |image| {
                image
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|pixel| pixel[..3] == color)
                    .count()
            })
        };

        assert!(
            text.contains(&format!(
                "\n1.60 s, 2.30 s, 2.80 s show the same frame #{total}."
            )),
            "{text}"
        );
        assert!(
            has_cell != no_image_note.contains(&format!("#{total} at ")),
            "{text}"
        );
        assert_eq!(
            has_cell && header.ends_with(" (screenshot)"),
            text.contains(&format!("Frame #{total} at "))
                && text
                    .contains(" has no image of its own; its cell is Grey Hack's screenshot at "),
            "{text}"
        );

        if has_cell {
            assert!(count_pixels([0x30, 0x50, 0xd0]) > 0, "{text}");
            assert_eq!(count_pixels([0xd0, 0x30, 0x30]), 0, "{text}");
        }
    });
}

#[test]
fn should_take_the_screenshot_of_an_in_game_run_stopped_by_its_timeout_before_the_stop() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "print(\"hello world\")\nwhile true\nwait(0.5)\nend while",
                    "in_game": true,
                    "timeout_seconds": 3,
                    "screenshot": true,
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().expect("text");
        let png = STANDARD
            .decode(result["content"][1]["data"].as_str().expect("image data"))
            .expect("base64");
        let image = RgbaImage::decode_png(&png).expect("a PNG");
        let bright_count = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[..3].iter().any(|channel| *channel > 120))
            .count();

        assert!(
            text.contains("The program was terminated after 3 seconds."),
            "{text}"
        );
        assert!(text.contains("Screenshot drawn by Grey Hack."), "{text}");
        assert!(bright_count > 100, "{bright_count} bright pixels: {text}");
    });
}

/// Unity's frames keep pace with the prints, so each print has a game frame of its own; a scene print can share one.
#[test]
fn should_count_the_game_frames_and_screenshots_of_paced_in_game_programs_consistently() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let scene = run_paced_probe(&mut client, PACED_SCENE_CODE).await;
        let lines = run_paced_probe(&mut client, PACED_LINE_CODE).await;

        assert_scene_counts(&scene);
        assert_eq!(assert_line_counts(&lines), 30, "{lines}");
        assert!(!lines.contains("several prints"), "{lines}");
    });
}

#[test]
fn should_count_the_game_frames_and_screenshots_of_paced_in_game_programs_while_the_window_is_covered()
 {
    run_with_game_window_cover(|options, _| async move {
        let mut client = Client::connect(options).await;
        let scene = run_paced_probe(&mut client, PACED_SCENE_CODE).await;
        let lines = run_paced_probe(&mut client, PACED_LINE_CODE).await;

        assert_scene_counts(&scene);
        assert_eq!(assert_line_counts(&lines), 30, "{lines}");
        assert!(!lines.contains("several prints"), "{lines}");
        assert!(scene.contains(COVER_NOTE), "{scene}");
        assert!(lines.contains(COVER_NOTE), "{lines}");
    });
}

/// Half-second game frames, as macOS gives a covered window, each take in two or three of the 200 ms prints.
#[test]
fn should_name_the_game_frames_that_showed_several_prints_at_once() {
    run_with_game_frame_interval(Duration::from_millis(500), |options| async move {
        let mut client = Client::connect(options).await;
        let scene = run_paced_probe(&mut client, PACED_SCENE_CODE).await;
        let lines = run_paced_probe(&mut client, PACED_LINE_CODE).await;
        let scene_frame_count = assert_scene_counts(&scene);
        let line_frame_count = assert_line_counts(&lines);

        assert!(scene_frame_count < 100, "{scene}");
        assert!((10..30).contains(&line_frame_count), "{lines}");
        assert!(read_multi_print_frame_count(&scene) > 0, "{scene}");
        assert!(read_multi_print_frame_count(&lines) > 0, "{lines}");
    });
}

#[test]
fn should_read_an_active_key_through_a_tap_in_the_game_as_in_the_simulator() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (vanilla, _) = client
            .call(
                "run",
                json!({
                    "code": KEY_LOG_CODE,
                    "params": ["--vanilla"],
                    "in_game": true,
                    "features": [],
                    "keys": create_key_overlap_schedule("a", "b"),
                    "keys_from": { "output": "ready" },
                }),
            )
            .await;
        let (capture, _) = client
            .call(
                "run",
                json!({
                    "code": KEY_LOG_CODE,
                    "in_game": true,
                    "keys": create_key_overlap_schedule("a", "b"),
                    "keys_from": { "output": "ready" },
                }),
            )
            .await;
        let (platformer, _) = client
            .call(
                "run",
                json!({
                    "code": KEY_LOG_CODE,
                    "in_game": true,
                    "keys": create_key_overlap_schedule("RightArrow", " "),
                    "keys_from": { "output": "ready" },
                }),
            )
            .await;

        assert_single_key_log(&vanilla, "a", "b");
        assert_key_capture_log(&capture, "a", "b");
        assert_key_capture_log(&platformer, "RightArrow", " ");
    });
}

#[test]
fn should_retain_variables_between_in_game_repl_evaluations() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (start, _) = client
            .call(
                "session_start",
                json!({ "kind": "repl", "in_game": true, "code": "count = 5" }),
            )
            .await;
        let (assignment, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "x = 6 * 7\nx" }),
            )
            .await;
        let (value, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 1, "code": "x + count" }),
            )
            .await;

        let (end, _) = client.call("session_end", json!({ "session": 1 })).await;

        client
            .call("session_start", json!({ "kind": "repl", "in_game": true }))
            .await;

        let exit_start = std::time::Instant::now();
        let (exit, _) = client
            .call(
                "session_evaluate",
                json!({ "session": 2, "code": "exit(\"bye\")" }),
            )
            .await;
        let exit_time = exit_start.elapsed();
        // A repl stays stopped after its code, also after `exit`, until it ends; ending it doesn't wait for the hook's
        // report while the program finishes.
        let exit_end_start = std::time::Instant::now();
        let (exit_end, _) = client.call("session_end", json!({ "session": 2 })).await;
        let exit_end_time = exit_end_start.elapsed();

        assert!(start.starts_with("Session 1 is ready"), "{start}");
        assert!(
            exit.starts_with("Evaluated.") && exit_time < Duration::from_secs(5),
            "{exit_time:?}: {exit}"
        );
        assert!(
            exit_end.starts_with("Session 2 has ended.") && exit_end_time < Duration::from_secs(2),
            "{exit_end_time:?}: {exit_end}"
        );
        assert!(assignment.starts_with("Value: 42 (number)"), "{assignment}");
        assert!(value.starts_with("Value: 47 (number)"), "{value}");
        assert!(
            end.starts_with("Session 1 has ended. The program was terminated."),
            "{end}"
        );
    });
}

const PACED_SCENE_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["00000000", "d03030"])
ball = scene.Image.create(4, 4, scene.encode([1] * 16))
view = scene.Scene.create(0, 0, 448, 224, 2, "203060")
sprites = []
for i in range(1, 20)
	sprites.push(view.add_sprite(ball, (i * 37) % 440, (i * 53) % 220))
end for
for f in range(1, 180)
	started = time
	for s in sprites
		s.x = (s.x + 1) % 448
	end for
	view.place(sprites)
	view.show
	rest = 1 / 60 - (time - started)
	if rest < 0.01 then rest = 0.01
	wait(rest)
end for
print("done")"#;

const PACED_LINE_CODE: &str =
    "for i in range(1, 30)\n\tprint(\"line \" + i + \" of the probe\")\n\twait(0.2)\nend for";

async fn run_paced_probe(client: &mut Client, code: &str) -> String {
    let (text, is_error) = client
        .call(
            "run",
            json!({
                "code": code,
                "in_game": true,
                "performance": true,
                "frames": { "every_seconds": 1 },
                "timeout_seconds": 60,
            }),
        )
        .await;

    assert!(!is_error, "{text}");

    text
}

fn assert_scene_counts(text: &str) -> usize {
    let frame_count = read_count(text, "\nGame frames: ", " in ");
    let command_frame_count = read_count(
        text,
        "\nGrey Hack ran the terminal-extension commands of ",
        " game frame",
    );

    assert!(
        text.contains("\nGame frames carried 180 scene frames (`Show` commands): median "),
        "{text}"
    );
    assert!(
        (command_frame_count..=command_frame_count + 1).contains(&frame_count)
            && frame_count <= 181,
        "{text}"
    );
    assert_game_frame_images(text);

    frame_count
}

fn assert_line_counts(text: &str) -> usize {
    let frame_count = read_count(text, "\nGame frames: ", " in ");

    assert_eq!(
        read_count(
            text,
            "\nGrey Hack's terminal laid out printed text in ",
            " game frame"
        ),
        frame_count,
        "{text}"
    );
    assert_game_frame_images(text);
    // A slow first image can skip the next.
    assert!(
        read_count(text, "\nGrey Hack drew images of ", " of ") + 1 >= frame_count,
        "{text}"
    );

    frame_count
}

fn assert_game_frame_images(text: &str) {
    assert!(text.contains("Frame images drawn by Grey Hack."), "{text}");
    assert!(text.contains("\nGrey Hack drew images of "), "{text}");
}

fn read_multi_print_frame_count(text: &str) -> usize {
    text.split_once(" game frames showed several prints at once")
        .map_or(0, |(before, _)| {
            let (count, _) = before
                .rsplit_once('\n')
                .map_or(before, |(_, line)| line)
                .split_once(" of ")
                .expect("a count of game frames");

            count.parse().expect("a number")
        })
}

fn read_count(text: &str, before: &str, after: &str) -> usize {
    let (_, remainder) = text
        .split_once(before)
        .unwrap_or_else(|| panic!("no {before:?} in {text}"));
    let (count, _) = remainder.split_once(after).expect("the count's end");

    count
        .parse()
        .unwrap_or_else(|_| panic!("{count:?} is not a count"))
}

fn create_probe_keys() -> Vec<serde_json::Value> {
    PROBE_KEYS
        .iter()
        .map(|(key, press, release)| {
            json!({ "key": key, "at_seconds": press, "duration_seconds": release - press })
        })
        .collect()
}

/// Every probe key is pressed once, active within 0.6 s of its press and released within 0.6 s of its release.
fn assert_probe_keys(text: &str) {
    let lines: Vec<(f64, &str, &str)> = text
        .lines()
        .filter_map(|line| {
            let (time, remainder) = line.trim().split_once(" active=")?;
            let (active_keys, presses) = remainder.split_once(" presses=")?;

            Some((time.parse().ok()?, active_keys, presses))
        })
        .collect();
    let presses: Vec<&str> = lines
        .iter()
        .flat_map(|(_, _, presses)| presses.split(',').filter(|key| !key.is_empty()))
        .collect();

    assert_eq!(presses, ["w", "RightArrow", "LeftArrow"], "{text}");

    for (key, press, release) in PROBE_KEYS {
        let is_active = |active_keys: &str| active_keys.split('+').any(|active| active == key);
        let (active_time, _, _) = lines
            .iter()
            .find(|(_, active_keys, _)| is_active(active_keys))
            .unwrap_or_else(|| panic!("{key} is never active:\n{text}"));
        let (release_time, _, _) = lines
            .iter()
            .find(|(time, active_keys, _)| time > active_time && !is_active(active_keys))
            .unwrap_or_else(|| panic!("{key} is never released:\n{text}"));

        assert!(
            (press..=press + 0.6).contains(active_time),
            "{key} active at {active_time}:\n{text}"
        );
        assert!(
            (release..=release + 0.6).contains(release_time),
            "{key} released at {release_time}:\n{text}"
        );
    }
}

#[test]
fn should_report_the_line_clear_screen_discarded_in_game() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": MISSING_LINE_CODE, "in_game": true, "commands": true }),
            )
            .await;
        let note = "1 terminal-extension line never arrived, e.g. discarded by clear_screen.";

        assert!(!is_error, "{text}");
        assert!(text.contains("missing 1 failures 0"), "{text}");
        assert!(
            text.starts_with(&format!("The program completed.\n{note}")),
            "{text}"
        );
        assert!(text.contains(&format!("scroll_lock 1. {note}")), "{text}");
    });
}

/// `Transaction.commit` returns within one game frame.
const COMMIT_LOOP_CODE: &str = r#"#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import scene from "greybel:scene"
greybel.init
term.maximize
transaction = greybel.Transaction.create
start_time = time
for i in range(1, 60)
	transaction.begin
	scene.palette(["000000"])
	result = transaction.commit
	print("commit " + i, true)
end for
print("60 commits in " + round((time - start_time) * 1000) + " ms")"#;

#[test]
fn should_not_slow_the_game_frames_of_a_profiled_in_game_run() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let mut times = [Vec::new(), Vec::new(), Vec::new()];
        let mut frames_text = String::new();

        for _ in 0..3 {
            for (index, option) in [
                json!({}),
                json!({ "performance": true }),
                json!({ "frames": { "count": 1 } }),
            ]
            .into_iter()
            .enumerate()
            {
                let mut request = json!({ "code": COMMIT_LOOP_CODE, "in_game": true });

                request
                    .as_object_mut()
                    .expect("a request object")
                    .extend(option.as_object().expect("an option object").clone());

                let (text, is_error) = client.call("run", request).await;

                assert!(!is_error, "{text}");
                times[index].push(read_count(&text, "\n60 commits in ", " ms"));

                if index == 2 {
                    frames_text = text;
                }
            }
        }

        for list in &mut times {
            list.sort_unstable();
        }

        let [plain, performance, frames] = [&times[0], &times[1], &times[2]].map(|list| list[1]);

        assert!(
            performance * 100 <= plain * 115,
            "plain {plain} ms, performance {performance} ms: {times:?}"
        );
        assert!(
            frames * 100 <= plain * 140,
            "plain {plain} ms, frames {frames} ms: {times:?}"
        );
        assert!(
            frames_text.contains("\nGrey Hack drew images of ")
                && frames_text.contains(
                    " of the run (after each image it skips images for four times its time)."
                ),
            "{frames_text}"
        );
    });
}

#[test]
fn should_drive_a_login_form_in_game_as_in_the_simulator() {
    let code = "w = create_window(\"Login\", 300, 200)
w.add_label(\"title\", \"Welcome\")
w.add_input(\"user\", \"\")
w.add_input(\"pass\", \"\", 1)
w.add_button(\"ok\", \"OK\")
w.show
while true
\te = w.wait_event
\tif e == null or e.type == \"close\" then break
\tif e.type == \"click\" then print(\"login \" + e.values.user + \" \" + e.values.pass)
end while
print(\"done\")";
    let case = json!({
        "window_events": [
            {"set": {"user": "bob", "pass": "secret"}, "at_seconds": 0.3},
            {"click": "ok", "at_seconds": 0.5},
            {"close": true, "at_seconds": 1.5}
        ],
        "window_events_from": "window",
        "expected_output": "login bob secret\ndone",
        "expected_window": {
            "title": "Login",
            "contains": ["Welcome"],
            "values": {"user": "bob", "pass": "secret"},
            "closed": true
        }
    });

    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (game, is_game_error) = client
            .call(
                "run_tests",
                json!({ "code": code, "in_game": true, "cases": [case], "terminal_on_pass": true }),
            )
            .await;
        let (simulator, is_simulator_error) = client
            .call(
                "run_tests",
                json!({ "code": code, "cases": [case], "terminal_on_pass": true }),
            )
            .await;

        assert!(!is_game_error, "{game}");
        assert!(game.starts_with("1 of 1 cases passed."), "{game}");
        assert!(!is_simulator_error, "{simulator}");
        assert!(simulator.starts_with("1 of 1 cases passed."), "{simulator}");
    });
}

#[test]
fn should_compile_and_launch_a_split_build_imported_as_documented() {
    let directory = format!("/root/split{}", std::process::id());
    let folder = ImportProject::create("game-import-split", &directory, true);

    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (build, import) = ImportProject::build_and_import(&mut client, &folder).await;
        let resources = ImportProject::read_ingame_folder(&build);
        let code = format!(
            "print(\"build: \" + get_shell.build(\"{resources}/main.src\", \"{directory}\", 0))\nget_shell.launch(\"{directory}/main\")"
        );
        let (text, is_error) = client
            .call("run", json!({ "code": code, "in_game": true }))
            .await;

        assert!(build.contains("main.2.src"), "{build}");
        assert!(!is_error, "{text}");
        assert!(
            text.contains("build: \n") && text.contains(ImportProject::OUTPUT),
            "{import}\n{text}"
        );

        let _ = std::fs::remove_dir_all(&folder);
    });
}

#[test]
fn should_refuse_an_in_game_run_of_an_entry_file_with_export() {
    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "export result = function()\n\treturn 42\nend function\nprint(result)",
                    "in_game": true,
                }),
            )
            .await;

        assert!(is_error, "{text}");
        assert!(
            text.contains(":1:1: `export` only works in a module loaded with `#import`"),
            "{text}"
        );
        assert!(!text.contains("Undefined Identifier"), "{text}");
    });
}

#[test]
fn should_compile_and_launch_a_build_with_files_loaded_once_from_modules() {
    let directory = format!("/root/once{}", std::process::id());
    let folder = create_project_from_files(
        "game-once-loads",
        &[
            (
                "greybel.json",
                &format!(r#"{{ "build": {{ "ingameDirectory": "{directory}" }} }}"#),
            ),
            (
                "main.src",
                "#import a from \"a.src\"\n#import b from \"b.src\"\nprint(\"sum \" + (a + b + LIBV + UTIL))",
            ),
            (
                "a.src",
                "import_code(\"lib.src\")\n#include_once \"util.src\"\nmodule.exports = LIBV",
            ),
            (
                "b.src",
                "import_code(\"lib.src\")\n#include_once \"util.src\"\nmodule.exports = UTIL",
            ),
            ("lib.src", "LIBV = 1\nprint(\"lib\")"),
            ("util.src", "UTIL = 2\nprint(\"util\")"),
        ],
    );

    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (build, import) = ImportProject::build_and_import(&mut client, &folder).await;
        let resources = ImportProject::read_ingame_folder(&build);
        let code = format!(
            "print(\"build: \" + get_shell.build(\"{resources}/main.src\", \"{directory}\", 0))\nget_shell.launch(\"{directory}/main\")"
        );
        let (text, is_error) = client
            .call("run", json!({ "code": code, "in_game": true }))
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("build: \n") && text.contains("lib\nutil\nsum 6"),
            "{build}\n{import}\n{text}"
        );

        let _ = std::fs::remove_dir_all(&folder);
    });
}

#[test]
fn should_pass_the_doom_example_cases_in_the_game() {
    let cases_path = format!("{DOOM}/tests/game_cases.json");
    let count = read_all_cases(&cases_path).len();

    run_with_game(|options| async move {
        let mut client = Client::connect(options).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({ "project": DOOM, "cases_path": cases_path, "in_game": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with(&format!("{count} of {count} cases passed.")),
            "{text}"
        );
    });
}
