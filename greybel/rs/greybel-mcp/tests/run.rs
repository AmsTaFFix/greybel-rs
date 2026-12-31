use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greybel_mcp::ServerOptions;
use greybel_runtime_client::RuntimeWorld;
use greybel_terminal_extension::{
    Area, Command, CommandBatch, Compression, Placement, Point, SceneKind, SceneRectangle,
};
use greybel_test_support::game::message_hook::{MockMessageHook, Reply};
use greybel_test_support::port::PortProbe;
use greyhack_message_hook_client::Payload;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
use greyhack_message_hook_client::protocol::provider::{
    ContextCompletionRpc, ContextCreationRpc, ContextWorkRpc, MessageHookNotification,
    PrintSentClientRpc, StatusRpc, TerminalFrameRpc, TerminalImageRpc, TerminalImageSupportRpc,
};
use serde_json::json;
use typedef_core::Bytes;

use crate::support::code::{
    SPRITE_MOTION_CODE, create_pack_project, create_png, create_project_from_files, create_row_png,
    create_sprite_pack_project,
};
use crate::support::run::{
    KEY_LOG_CODE, assert_key_capture_log, assert_single_key_log, create_key_overlap_schedule,
    create_transaction_key_code, read_complete_png, read_key_clock_start, read_key_lines,
    read_listed_keys, start_game_hook_with_key_log, start_game_hook_with_output,
    start_game_hook_with_paced_updates, start_game_hook_with_updates,
    start_game_hook_with_window_cover, start_single_player_hook,
};
use crate::support::{Client, create_options, run, run_in_current_directory};

#[test]
fn should_run_a_program_with_its_params_and_input() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "name = user_input(\"Name: \")\nprint(\"<b>hi</b> \" + name + \" \" + params[0])",
                    "params": ["p1"],
                    "input": ["Ada"],
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");
        assert_eq!(
            result["content"]
                .as_array()
                .and_then(|contents| contents.last())
                .expect("world")["text"],
            "World: seed \"test\" (shared)."
        );
        assert_eq!(
            text,
            "The program completed.\n\nTerminal:\nName: Ada\nhi Ada p1\n"
        );
    });
}

#[test]
fn should_run_with_the_terminal_extension_by_default() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");
        assert!(text.contains("available 1"), "{text}");
    });
}

#[test]
fn should_run_without_the_terminal_extension() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "#import greybel from \"greybel:util\"\nprint(\"x\" * 300)\nprint(\"available \" + greybel.init)",
                    "features": [],
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");
        assert!(text.contains("available 0"), "{text}");
        assert!(!text.contains("]gb;"), "{text}");
        assert!(!text.contains("<size=0>"), "{text}");
        assert!(text.contains("Press any key to continue"), "{text}");
    });
}

#[test]
fn should_print_command_lines_as_text_without_the_terminal_extension() {
    let command_batch = CommandBatch::write_commands(&[Command::ScrollLock { is_locked: true }]);
    let literal = command_batch
        .replace('"', "\"\"")
        .replace('\u{1b}', "\" + char(27) + \"")
        .replace('\u{7}', "\" + char(7) + \"");
    let code = format!("print(\"{literal}\")");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result("run", json!({ "code": code, "features": [] }))
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");
        assert!(text.contains("]gb;"), "{text}");
    });
}

#[test]
fn should_upload_asset_changes_and_delete_absent_assets() {
    let manifest = |exclude: &str| {
        format!(
            r#"{{"entries": ["main.src"], "build": {{"assets": {{"files": ["maps/*.txt"], "exclude": [{exclude}], "ingameFolder": "/home/assets"}}}}, "run": {{"seed": "asset-record-{}"}}}}"#,
            std::process::id()
        )
    };
    let folder = create_project_from_files(
        "asset-record",
        &[
            ("greybel.json", &manifest("")),
            (
                "main.src",
                "computer = get_shell.host_computer\nprint(computer.File(#envar ASSET_FOLDER + \"maps/a.txt\").get_content + \" \" + typeof(computer.File(#envar ASSET_FOLDER + \"maps/b.txt\")))",
            ),
            ("maps/a.txt", "a1"),
            ("maps/b.txt", "b"),
        ],
    );
    let entry = folder.join("main.src").display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut texts = Vec::new();

        for step in 0..4 {
            if step == 2 {
                std::fs::write(folder.join("maps/a.txt"), "a2").expect("changes an asset");
            }

            if step == 3 {
                std::fs::write(folder.join("greybel.json"), manifest(r#""maps/b.txt""#))
                    .expect("excludes an asset");
            }

            let (text, is_error) = client.call("run", json!({ "path": entry })).await;

            assert!(!is_error, "{text}");
            texts.push(text);
        }

        for (text, (summary, output)) in texts.iter().zip([
            ("Assets: 2 written, 0 unchanged, 0 deleted.", "a1 file"),
            ("Assets: 0 written, 2 unchanged, 0 deleted.", "a1 file"),
            ("Assets: 1 written, 1 unchanged, 0 deleted.", "a2 file"),
            ("Assets: 0 written, 1 unchanged, 1 deleted.", "a2 null"),
        ]) {
            assert!(text.contains(summary), "{text}");
            assert!(text.contains(output), "{text}");
            assert!(
                text.contains("Environment (run values of #envar and #if): ASSET_FOLDER = \""),
                "{text}"
            );
        }
    });
}

/// A generator rewrites the bundled files and the pack's image together, keeping each file's length, so the bundle
/// module stays current until a length changes.
#[test]
fn should_run_with_bundled_files_and_pack_images_rewritten_together_between_runs() {
    let folder = create_project_from_files(
        "regenerated-assets",
        &[
            (
                "greybel.json",
                &format!(
                    r#"{{"entries": ["main.src"], "build": {{"assets": {{"files": ["data/*.txt"], "ingameFolder": "/home/regenerated", "bundle": {{"module": "gen/assets.src"}}}}, "pack": [{{"files": ["art/*.png"], "palette": "palette.txt", "output": "art.pak", "module": "gen/art.src"}}]}}, "run": {{"seed": "regenerated-assets-{}", "user": "Root"}}}}"#,
                    std::process::id()
                ),
            ),
            (
                "main.src",
                "#import assets from \"gen/assets.src\"\nprint(assets.read(\"data/a.txt\") + assets.read(\"data/b.txt\") + assets.read(\"data/c.txt\"))",
            ),
            (
                "gen/assets.src",
                "// Generated by greybel from build.assets.bundle; edit greybel.json instead.\n",
            ),
            (
                "gen/art.src",
                "// Generated by greybel pack from build.pack \"art.pak\"; edit greybel.json instead.\nexport const FILES = []\nexport const IMAGES = {}\n",
            ),
            ("palette.txt", "0000ff ff0000"),
        ],
    );
    let project = folder.display().to_string();
    let entry = folder.join("main.src").display().to_string();
    let write = |version: &str, b_text: &str, color: [u8; 3]| {
        for name in ["art", "data"] {
            std::fs::create_dir_all(folder.join(name)).expect("creates the folder");
        }

        for (name, text) in [("a", version), ("b", b_text), ("c", version)] {
            std::fs::write(
                folder.join(format!("data/{name}.txt")),
                format!("{name}{text}|"),
            )
            .expect("writes an asset");
        }

        std::fs::write(folder.join("art/tiles.png"), create_png(color)).expect("writes the image");
    };
    let note = "The build.assets.bundle module gen/assets.src doesn't match the assets";

    run(async {
        let mut client = Client::connect(create_options()).await;

        write("1", "1", [255, 0, 0]);

        let (build, is_build_error) = client
            .call(
                "build",
                json!({ "project": project, "output": folder.join("build").display().to_string() }),
            )
            .await;

        assert!(!is_build_error, "{build}");

        let mut call = async || {
            let (text, is_error) = client.call("run", json!({ "path": entry })).await;

            assert!(!is_error, "{text}");

            text
        };
        let first = call().await;

        write("2", "2", [0, 0, 255]);

        let rewrite_result = call().await;
        let repeat_result = call().await;

        write("3", "3 longer", [255, 0, 0]);

        let length_change_result = call().await;

        for (text, output, has_note) in [
            (&first, "a1|b1|c1|", false),
            (&rewrite_result, "a2|b2|c2|", false),
            (&repeat_result, "a2|b2|c2|", false),
            (&length_change_result, "a3|b3 longer|c3|", true),
        ] {
            assert!(text.contains(&format!("Terminal:\n{output}\n")), "{text}");
            assert_eq!(text.contains(note), has_note, "{text}");
        }

        assert!(
            rewrite_result.contains("Assets: 2 written, 0 unchanged, 0 deleted."),
            "{rewrite_result}"
        );
        assert!(
            repeat_result.contains("Assets: 0 written, 2 unchanged, 0 deleted."),
            "{repeat_result}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_rewrite_an_asset_whose_world_content_differs_from_the_project() {
    let folder = create_project_from_files(
        "asset-integrity",
        &[
            (
                "greybel.json",
                &format!(
                    r#"{{"entries": ["main.src"], "build": {{"assets": {{"files": ["maps/*.txt"], "ingameFolder": "/home/assets"}}}}, "run": {{"seed": "asset-integrity-{}", "user": "Root"}}}}"#,
                    std::process::id()
                ),
            ),
            (
                "main.src",
                "file = get_shell.host_computer.File(\"/home/assets/maps/a.txt\")\nif params[0] == \"corrupt\" then file.set_content(\"bad\")\nprint(file.get_content)",
            ),
            ("maps/a.txt", "source"),
        ],
    );
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (first, is_first_error) = client
            .call("run", json!({ "project": project, "params": ["corrupt"] }))
            .await;
        let (second, is_second_error) = client
            .call("run", json!({ "project": project, "params": ["read"] }))
            .await;

        assert!(!is_first_error, "{first}");
        assert!(!is_second_error, "{second}");
        assert!(
            second.contains("Assets: 1 written, 0 unchanged, 0 deleted."),
            "{second}"
        );
        assert!(second.contains("Terminal:\nsource\n"), "{second}");
    });
}

#[test]
fn should_name_an_asset_at_another_path() {
    let folder = create_project_from_files(
        "asset-misplacement",
        &[
            (
                "greybel.json",
                r#"{"entries": ["main.src"], "build": {"assets": {"files": ["data/*.txt"], "ingameFolder": "/home/game"}}}"#,
            ),
            (
                "main.src",
                "print(typeof(get_shell.host_computer.File(\"/home/game/pal.txt\")))",
            ),
            ("data/pal.txt", "ff0000"),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "path": folder.join("main.src").display().to_string() }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("They are in /home/game/: data/pal.txt is /home/game/data/pal.txt."),
            "{text}"
        );
        assert!(
            text.contains(
                "File(\"/home/game/pal.txt\") found no file; the asset pal.txt is at /home/game/data/pal.txt."
            ),
            "{text}"
        );
    });
}

#[test]
fn should_resolve_import_changes_on_every_run() {
    let folder = create_project_from_files(
        "rewritten-imports",
        &[
            ("main.src", "import_code(\"lib.src\")"),
            ("lib.src", "print(\"old\")"),
        ],
    );
    let entry = folder.join("main.src").display().to_string();
    let library = folder.join("lib.src");
    let modification_time = std::time::SystemTime::now();

    run(async {
        let mut client = Client::connect(create_options()).await;

        for value in ["first", "second"] {
            std::fs::write(&library, format!("print(\"{value}\")")).expect("rewrites the import");
            std::fs::File::options()
                .write(true)
                .open(&library)
                .expect("opens the import")
                .set_modified(modification_time)
                .expect("sets the same modification time");

            let (text, is_error) = client.call("run", json!({ "path": entry })).await;

            assert!(!is_error, "{text}");
            assert!(text.contains(&format!("Terminal:\n{value}\n")), "{text}");
        }
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_report_unavailable_game_execution_without_simulation() {
    run(async {
        let mut no_game_client = Client::connect(create_options()).await;
        let (no_game_result, is_no_game_error) = no_game_client
            .call("run", json!({ "code": "print(1)", "in_game": true }))
            .await;
        let mut options = create_options();
        let port = PortProbe::find();

        options.allow_game = true;
        options.port = port;

        let mut client = Client::connect(options).await;
        let (unavailable, is_unavailable_error) = client
            .call("run", json!({ "code": "print(1)", "in_game": true }))
            .await;

        assert_eq!(
            (no_game_result.as_str(), is_no_game_error),
            (
                "This server doesn't run programs in the game; that needs a server started with `greybel mcp --allow-game`.",
                true
            )
        );
        assert!(is_unavailable_error, "{unavailable}");
        assert!(
            unavailable.contains(&format!(
                "Grey Hack's message hook doesn't respond on port {port}"
            )),
            "{unavailable}"
        );
        assert!(
            !unavailable.contains("The program completed"),
            "{unavailable}"
        );
    });
}

#[test]
fn should_name_a_private_world_in_the_result() {
    run(async {
        let mut options = create_options();
        let RuntimeWorld::Service(service) = options.runtime.world else {
            panic!("expected the shared test world");
        };

        options.runtime.world = RuntimeWorld::Private(service);

        let mut client = Client::connect(options).await;
        let result = client
            .call_for_result("run", json!({ "code": "print(1)", "seed": "private-seed" }))
            .await;

        assert_eq!(
            result["content"]
                .as_array()
                .and_then(|contents| contents.last())
                .expect("world")["text"],
            "World: seed \"private-seed\" (private)."
        );
    });
}

#[test]
fn should_report_a_crash_and_terminate_a_program_out_of_time() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (crash, _) = client.call("run", json!({ "code": "x = {}.y" })).await;
        let (timeout, _) = client
            .call(
                "run",
                json!({ "code": "while true\nend while", "timeout_seconds": 0.5 }),
            )
            .await;
        let (input, _) = client
            .call(
                "run",
                json!({ "code": "a = user_input(\"a: \")\nb = user_input(\"b: \")\nprint(a + \"|\" + b)", "input": ["1"] }),
            )
            .await;

        assert!(crash.starts_with("The program failed: "), "{crash}");
        assert!(crash.contains("at code.src:1:"), "{crash}");
        assert!(
            timeout.starts_with("The program was terminated after 0.5 seconds."),
            "{timeout}"
        );
        assert!(input.ends_with("Terminal:\na: 1\nb: 1|\n"), "{input}");
    });
}

#[test]
fn should_note_tags_the_terminal_shows_as_text() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call("run", json!({ "code": "print(\"<colr=red>x\")" }))
            .await;

        assert!(
            text.ends_with("\n\nDiagnostics:\nLine 1: TextMesh Pro shows `<colr=red>` as text."),
            "{text}"
        );
    });
}

#[test]
fn should_report_the_styles_of_the_terminal() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run",
                json!({ "code": "print(\"<color=#FF0000>red</color> plain\")", "report": "styles" }),
            )
            .await;

        assert!(
            text.ends_with("\n\nStyles:\nUnlisted lines are plain #00F0DD at 16.5px. Runs are separated by `|`: quoted text with the styles that differ from plain text, and layout tags where they start (`line-height=14px`) and end (`/line-height`).\n1: \"red\" #FF0000 | \" plain\""),
            "{text}"
        );
    });
}

#[test]
fn should_report_per_line_terminal_geometry() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(\"<size=8><line-height=8px>row<br>row\")", "report": "geometry" }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "\n\nGeometry:\nTop is the viewport y at the current scroll position; heights include Grey Hack's \
                 24 px minimum. Each row lists its layout top, baseline and the drawn bounds of its glyphs and marks.\n1: top=10px height=24px rows=2 drawn height=19.55px visible characters=6 tag characters=29\n  row 1: top=12.59px baseline=20.47px drawn top=16.25px bottom=20.81px\n  row 2: top=21.34px baseline=29.22px drawn top=24.99px bottom=29.55px\n2: top=34.01px height=24px rows=1 drawn height=0px visible characters=0 tag characters=0\n  row 1: top=34.01px baseline=34.01px drawn=empty"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_add_a_screenshot_of_the_terminal_window() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let result = client
            .call_for_result(
                "run",
                json!({ "code": "print(\"hi\")", "screenshot": true, "window_width": 400, "window_height": 120 }),
            )
            .await;

        let image = &result["content"][1];
        let png = STANDARD
            .decode(image["data"].as_str().expect("image data"))
            .expect("base64");

        assert_eq!(
            (
                image["type"].as_str(),
                image["mimeType"].as_str(),
                &png[..8],
                u32::from_be_bytes(png[16..20].try_into().expect("width")),
                u32::from_be_bytes(png[20..24].try_into().expect("height")),
            ),
            (
                Some("image"),
                Some("image/png"),
                &b"\x89PNG\r\n\x1a\n"[..],
                400,
                120
            )
        );
    });
}

#[test]
fn should_draw_the_scene_of_the_terminal_extension_into_the_screenshot() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "#import scene from \"greybel:scene\"",
            "#import term from \"greybel:terminal\"",
            "print(\"available \" + greybel.init)",
            "size = term.size",
            "print(\"size \" + size.width + \"x\" + size.height)",
            "view = scene.Scene.create(100, 20, 10, 5, 2, \"0000ff\")",
            "view.add_rectangle(0, 0, 5, 5, \"ff0000\")",
            "view.show",
        ]
        .join("\n");

        let result = client
            .call_for_result(
                "run",
                json!({ "code": code, "screenshot": true, "window_width": 400, "window_height": 120 }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().expect("text");
        let png = STANDARD
            .decode(result["content"][1]["data"].as_str().expect("image data"))
            .expect("base64");
        let image = greyhack_terminal_text::RgbaImage::decode_png(&png).expect("a PNG");
        let pixel = |x: u32, y: u32| {
            let offset = ((y * image.width + x) * 4) as usize;

            image.rgba[offset..offset + 4].to_vec()
        };

        assert!(text.contains("available 1\nsize 400x120"), "{text}");
        assert_eq!(pixel(100, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(109, 29), [255, 0, 0, 255]);
        assert_eq!(pixel(110, 20), [0, 0, 255, 255]);
        assert_eq!(pixel(119, 29), [0, 0, 255, 255]);
        assert_ne!(pixel(120, 30), [0, 0, 255, 255]);
    });
}

#[test]
fn should_capture_every_key_press_and_report_the_terminal_state_after_init() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "#import scene from \"greybel:scene\"",
            "#import term from \"greybel:terminal\"",
            "greybel.init",
            "view = scene.Scene.create(0, 0, 4, 4, 4)",
            "view.add_sprite(scene.ImagePack.create([], [[4, 4]]).images[0], 0, 0)",
            "view.show",
            "term.resize(500, 300)",
            "wait(0.3)",
            "state = term.state",
            "print(\"state \" + state.width + \"x\" + state.height + \" text \" + state.text_height + \" failure \" + state.failures[0].kind)",
            "keys = []",
            "start = time",
            "while time - start < 1.5",
            "\tkey = poll_input",
            "\tif key != \"\" then keys.push(key)",
            "\twait(0.05)",
            "end while",
            "print(\"keys \" + keys.join(\",\"))",
            "print(\"name \" + user_input(\"name? \"))",
        ]
        .join("\n");

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "terminal": "full",
                    "input": ["neo"],
                    "keys": [
                        { "at_seconds": 0.3, "key": "a" },
                        { "at_seconds": 0.35, "key": "b" },
                        { "at_seconds": 0.9, "key": "c" },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("state 500x300 text 268 failure sprite\nkeys a,b,c\nname? neo\nname neo"),
            "{text}"
        );
    });
}

#[test]
fn should_show_the_terminal_without_the_text_of_long_command_lines() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import scene from \"greybel:scene\"",
            "scene.palette([\"ff0000\"])",
            "view = scene.Scene.create(0, 0, 1, 1)",
            "px = scene.encode([0]) * 65536",
            "for i in range(1, 210)",
            "\tscene.Image.create(256, 256, px)",
            "\tif i % 20 == 0 then wait(0.01)",
            "end for",
            "view.add_sprite(scene.ImagePack.create([], [[1, 1]]).images[0], 0, 0)",
            "view.show",
            "print(\"done\")",
        ]
        .join("\n");

        let (text, _) = client
            .call("run", json!({ "code": code, "terminal": "full" }))
            .await;

        assert!(!text.contains("AAAA"), "{text}");
        assert!(
            text.contains("(image): images and the scene would use more than 67108864 bytes\n"),
            "{text}"
        );
        assert_eq!(text.matches("there is no image 211").count(), 1, "{text}");
        assert!(text.ends_with("there is no image 211\ndone\n"), "{text}");
    });
}

#[test]
fn should_report_the_buffer_use_and_overfull_updates_with_command_lines() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import scene from \"greybel:scene\"",
            "scene.palette([\"ff0000\"])",
            "screen = scene.Image.create(400, 300, scene.encode([0]) * 120000)",
            "screen.blit(screen, 0, 0, 1, 1, 0, 0, 1, 1, 128)",
            "view = scene.Scene.create(0, 0, 400, 300, 1)",
            "wait(0.3)",
            "print(\"x\" * 170000)",
            "view.show",
        ]
        .join("\n");

        let (text, _) = client
            .call(
                "run",
                json!({ "code": code, "terminal": "none", "performance": true }),
            )
            .await;

        assert!(
            text.contains("\nImages and scene: 1.2 MB of 67.1 MB at the end"),
            "{text}"
        );
        assert!(
            text.contains(
                "\nTerminal updates over Grey Hack's 160,000 characters that contained command lines: 1."
            ),
            "{text}"
        );
    });
}

#[test]
fn should_wait_before_command_lines_that_would_overfill_an_update() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "#import scene from \"greybel:scene\"",
            "scene.palette([\"ff0000\", \"0000ff\"])",
            "screen = scene.Image.create(300, 250, scene.encode([0] * 75000))",
            "view = scene.Scene.create(0, 0, 300, 250, 1)",
            "view.add_sprite(screen, 0, 0)",
            "frame = scene.encode([0] * 75000)",
            "texture = scene.Image.create(400, 250, scene.encode([1] * 100000))",
            "greybel.flush",
            "screen.frame(frame)",
            "screen.blit(texture, 0, 0, 10, 10)",
            "view.show",
            "print(\"done\")",
        ]
        .join("\n");

        let (text, _) = client
            .call(
                "run",
                json!({ "code": code, "terminal": "full", "performance": true }),
            )
            .await;

        assert!(text.contains("\ndone"), "{text}");
        assert!(!text.contains("terminal extension:"), "{text}");
        assert!(!text.contains("contained command lines"), "{text}");
    });
}

#[test]
fn should_exclude_cut_terminal_extension_commands_from_the_readable_text() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"ready\")\nprint(char(16384 + 7) * 300)\nprint(\"\u{4e2d}\u{6587}\")";

        let (text, _) = client
            .call("run", json!({ "code": code, "terminal": "text" }))
            .await;

        assert!(
            text.contains(
                "ready\n\u{4e2d}\u{6587}\n(2 lines of terminal-extension commands Grey Hack cut at an update over \
                 160,000 characters excluded)"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_read_report_true_as_the_summary() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"hello\")";

        let (flag, _) = client
            .call("run", json!({ "code": code, "report": true }))
            .await;
        let (summary, _) = client
            .call("run", json!({ "code": code, "report": "summary" }))
            .await;
        let (none, _) = client
            .call("run", json!({ "code": code, "report": false }))
            .await;
        let (invalid, is_error) = client
            .call("run", json!({ "code": code, "report": "all" }))
            .await;

        assert_eq!(flag, summary);
        assert!(flag.len() > none.len(), "{flag}\n{none}");
        assert!(is_error, "{invalid}");
        assert!(invalid.contains("summary"), "{invalid}");
    });
}

#[test]
fn should_show_each_function_s_time_per_frame_and_share() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "walls = function()",
            "  t = 0",
            "  for i in range(1, 3000)",
            "    t = t + i",
            "  end for",
            "end function",
            "floors = function()",
            "  t = 0",
            "  for i in range(1, 1000)",
            "    t = t + i",
            "  end for",
            "end function",
            "for frame in range(1, 6)",
            "  walls",
            "  floors",
            "  print(frame, true)",
            "  wait(0.02)",
            "end for",
        ]
        .join("\n");

        let (text, _) = client
            .call(
                "run",
                json!({ "code": code, "performance": true, "per_frame": true, "terminal": "none" }),
            )
            .await;
        let share = |name: &str| -> f64 {
            let line = text
                .lines()
                .find(|line| line.trim_start().starts_with(name))
                .unwrap_or_else(|| panic!("{name}: {text}"));
            let start = line.rfind('(').expect("a share") + 1;
            let end = line.rfind("% of frame work").expect("a share");

            line[start..end].parse().expect("a percentage")
        };

        assert!(text.contains(" ms per frame ("), "{text}");
        assert!(share("walls") > share("floors"), "{text}");
        assert!(share("walls") + share("floors") <= 101.0, "{text}");
    });
}

#[test]
fn should_list_the_commands_of_a_compressed_batch() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let line = CommandBatch::new()
            .with_compression(Compression::Deflate { level: 9 })
            .write(&[
                Command::Image {
                    image: 10,
                    width: 8,
                    height: 8,
                    has_pivot: true,
                    pivot: Point { x: 4.5, y: 8.0 },
                    pixels: vec![1; 64],
                },
                Command::Image {
                    image: 11,
                    width: 2,
                    height: 1,
                    has_pivot: false,
                    pivot: Point { x: 0.0, y: 0.0 },
                    pixels: vec![0, 3],
                },
            ]);
        let code = format!(
            "print(char(27) + \"{}\" + char(7))",
            &line[1..line.len() - 1]
        );

        let (text, _) = client
            .call("run", json!({ "code": code, "commands": true }))
            .await;

        assert!(
            text.contains(&format!(
                "Terminal-extension commands: 1 line of {} characters; image 2.",
                line.encode_utf16().count()
            )),
            "{text}"
        );
        assert!(
            text.contains("\n- image image=11 width=2 height=1 pixels=[0, 3]"),
            "{text}"
        );
        assert!(
            text.contains("\n- image image=10 width=8 height=8 pivot=[4.5, 8] pixels=<64 items>"),
            "{text}"
        );
    });
}

#[test]
fn should_report_the_terminal_extension_lines_that_never_arrived() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "#import term from \"greybel:terminal\"",
            "#import { extension, create_line } from \"greybel:extension\"",
            "#import codec from \"greybel:termbase/terminal-extension\"",
            "native_print = @print",
            "native_clear_screen = @clear_screen",
            "greybel.init",
            "command = codec.encode_scroll_lock(1)",
            "native_print(create_line(extension.queue.take_sequence, [command[0]], [command[1]]))",
            "native_clear_screen",
            "term.scroll_lock(0)",
            "greybel.flush",
            "wait(0.2)",
            "state = term.state",
            "print(\"missing \" + state.missing_line_count + \" failures \" + state.failure_count)",
        ]
        .join("\n");

        let (text, _) = client
            .call("run", json!({ "code": code, "commands": true }))
            .await;
        let note = "1 terminal-extension line never arrived, e.g. discarded by clear_screen.";

        assert!(text.contains("missing 1 failures 0"), "{text}");
        assert!(
            text.starts_with(&format!("The program completed.\n{note}")),
            "{text}"
        );
        assert!(
            text.contains(&format!("scroll_lock 1. {note}\nThe first 1 commands:")),
            "{text}"
        );
    });
}

#[test]
fn should_list_terminal_extension_command_output() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import scene from \"greybel:scene\"",
            "scene.palette([\"ff0000\", \"00ff00\"])",
            "screen = scene.Image.create(4, 4, [0] * 16)",
            "screen.frame([0] * 16)",
            "screen.blit(scene.ImagePack.create([], [[1, 1]]).images[0], 0, 0)",
            "view = scene.Scene.create(0, 0, 4, 4, 2)",
            "view.show",
            "print(\"shown\")",
        ]
        .join("\n");

        let (text, _) = client
            .call("run", json!({ "code": code, "commands": true }))
            .await;

        assert!(
            text.contains(" characters; blit 1, frame 1, image 1, palette 1, scene 1, show 1."),
            "{text}"
        );
        assert!(
            text.contains(
                "\n- scene kind: Flat, area: SceneRectangle { x: 0.0, y: 0.0, width: 4, height: 4 }, scale: 2.0, background: 255\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("\n- frame image=1 pixels=<16 items>"),
            "{text}"
        );
        assert!(
            text.contains("command 3 (blit): there is no image 2"),
            "{text}"
        );
    });
}

#[test]
fn should_remove_and_replace_lines_of_the_terminal_text() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import term from \"greybel:terminal\"",
            "print(\"one\")",
            "print(\"two\")",
            "print(\"three\")",
            "term.remove_lines(1)",
            "term.replace_line(0, \"<b>TWO</b>\")",
            "print(\"four\")",
        ]
        .join("\n");

        let (text, _) = client
            .call("run", json!({ "code": code, "terminal": "full" }))
            .await;

        assert!(text.ends_with("Terminal:\none\nTWO\nfour\n"), "{text}");
    });
}

#[test]
fn should_compare_the_screenshot_with_a_picture() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-compare-{}", std::process::id()));
    let reference = folder.join("reference.png");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"<color=#f00>compare</color>\")";

        client
            .call(
                "run",
                json!({ "code": code, "screenshot_path": reference, "images": "saved" }),
            )
            .await;

        let (difference, _) = client
            .call(
                "run",
                json!({ "code": code, "compare_image": reference, "compare": "difference" }),
            )
            .await;
        let (colors, _) = client
            .call(
                "run",
                json!({ "code": code, "compare_image": reference, "compare": "colors" }),
            )
            .await;
        let side = client
            .call_for_result("run", json!({ "code": code, "compare_image": reference }))
            .await;
        let side_text = side["content"][0]["text"].as_str().unwrap_or_default();
        let image_count = side["content"].as_array().map_or(0, |contents| {
            contents
                .iter()
                .filter(|content| content["type"] == "image")
                .count()
        });

        assert!(difference.contains("Mean difference 0.0%."), "{difference}");
        assert!(
            colors.contains(
                "(brightness +0%); 100% of the pixels share a color bin (4 levels per channel)."
            ) && colors.contains("\n  row 4 column 4: "),
            "{colors}"
        );
        assert!(
            side_text.contains(
                "reference.png (1000×600 px) on the left, the screenshot on the right, both 600 px high."
            ),
            "{side_text}"
        );
        assert_eq!(image_count, 2);
    });
    std::fs::remove_dir_all(&folder).expect("removes the folder");
}

#[test]
fn should_save_a_comparison_with_a_picture_region() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-compare-save-{}", std::process::id()));
    let reference = folder.join("reference.png");
    let comparison = folder.join("comparison.png");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"<color=#f00>compare</color>\")";

        client
            .call(
                "run",
                json!({
                    "code": code,
                    "screenshot_path": reference,
                    "window_width": 1200,
                    "images": "saved"
                }),
            )
            .await;

        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": code,
                    "compare_image": reference,
                    "compare_region": { "x": 0, "y": 0, "width": 1000, "height": 600 },
                    "compare": "difference",
                    "compare_path": comparison,
                    "images": "saved"
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let image_count = result["content"].as_array().map_or(0, |contents| {
            contents
                .iter()
                .filter(|content| content["type"] == "image")
                .count()
        });

        assert!(text.contains("cropped to 1000×600 px at (0, 0)"), "{text}");
        assert!(!text.contains("was clipped"), "{text}");
        assert!(text.contains("Mean difference 0.0%."), "{text}");
        assert!(
            text.contains(&format!(
                "Saved the comparison image to {}.",
                comparison.display()
            )),
            "{text}"
        );
        assert_eq!(image_count, 0);
        assert!(comparison.is_file());
    });
    std::fs::remove_dir_all(&folder).expect("removes the folder");
}

#[test]
fn should_note_a_compare_region_past_the_picture() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-compare-clip-{}", std::process::id()));
    let reference = folder.join("reference.png");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"clip\")";

        client
            .call(
                "run",
                json!({ "code": code, "screenshot_path": reference, "images": "saved" }),
            )
            .await;

        let (text, _) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "compare_image": reference,
                    "compare_region": { "x": 800, "y": 0, "width": 400, "height": 600 },
                    "images": "saved"
                }),
            )
            .await;

        assert!(
            text.contains(
                "compare_region 400×600 px at (800, 0) extends past the 1000×600 px picture and was clipped to it."
            ),
            "{text}"
        );
        assert!(text.contains("cropped to 200×600 px at (800, 0)"), "{text}");
    });
    std::fs::remove_dir_all(&folder).expect("removes the folder");
}

#[test]
fn should_name_the_origin_of_the_times_when_no_frame_was_recorded_in_them() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "frames": { "from_seconds": 50, "changes": true }, "images": "saved" }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "\n\nFrames: none recorded from 50.00 s, in seconds since the program started."
            ),
            "{text}"
        );
    });
}

#[test]
fn should_crop_and_scale_screenshots_and_frame_files() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-crop-{}", std::process::id()));

    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "print(\"one\")\nwait(0.1)\nprint(\"two\")",
                    "screenshot_path": folder.join("screenshot.png").display().to_string(),
                    "window_width": 400,
                    "window_height": 120,
                    "region": { "x": 10, "y": 20, "width": 30, "height": 40 },
                    "scale": 2,
                    "frames": { "count": 2, "separate": true, "folder": folder.display().to_string() },
                    "images": "saved"
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");

        let screenshot = folder.join("screenshot.png");
        let png = read_complete_png(&screenshot);

        assert_eq!(
            u32::from_be_bytes(png[16..20].try_into().expect("width")),
            60
        );
        assert_eq!(
            u32::from_be_bytes(png[20..24].try_into().expect("height")),
            80
        );

        let entries: Vec<_> = std::fs::read_dir(&folder)
            .expect("frame folder")
            .map(|entry| entry.expect("frame").path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("frame-"))
            })
            .collect();

        assert_eq!(entries.len(), 2, "{text}");

        for path in entries {
            let png = read_complete_png(&path);

            assert_eq!(
                u32::from_be_bytes(png[16..20].try_into().expect("width")),
                60
            );
            assert_eq!(
                u32::from_be_bytes(png[20..24].try_into().expect("height")),
                80
            );
        }
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_record_each_game_frame_with_its_prints_and_image() {
    run(async {
        let hook = start_game_hook_with_updates(|context_id| {
            let show = CommandBatch::write_commands(&[Command::Show]);

            (1..=6_i64)
                .map(|update| {
                    let print = MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text(&show),
                        replace_text: false,
                        window_pid: 42,
                    });
                    let game_frame = (update % 3 == 0).then(|| {
                        MockMessageHook::create_reply(create_game_frame(
                            context_id,
                            update * 30_000,
                            Some(create_png([255, 0, 0])),
                        ))
                    });
                    let reply: Reply = Box::new(move |channel| {
                        print(channel);

                        if let Some(game_frame) = game_frame {
                            game_frame(channel);
                        }
                    });

                    reply
                })
                .collect()
        });
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "performance": true, "frames": { "count": 4 } }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("\nGame frames: 2 in "), "{text}");
        assert!(
            text.contains("\n2 of 2 game frames showed several prints at once, up to 3 in one."),
            "{text}"
        );
        assert!(text.contains("Frame images drawn by Grey Hack."), "{text}");
        assert!(!text.contains("screenshots cover"), "{text}");
    });
}

#[test]
fn should_request_frame_images_from_grey_hack_only_for_frames() {
    run(async {
        let mut capture_frames = Vec::new();

        for request in [
            json!({ "code": "print(1)", "in_game": true }),
            json!({ "code": "print(1)", "in_game": true, "performance": true }),
            json!({ "code": "print(1)", "in_game": true, "frames": { "count": 1 } }),
        ] {
            let mut hook = start_game_hook_with_updates(|_| Vec::new());
            let mut client = Client::connect(ServerOptions {
                allow_game: true,
                port: hook.port,
                ..create_options()
            })
            .await;
            let (text, is_error) = client.call("run", request).await;

            assert!(!is_error, "{text}");

            while let Ok(message) = hook.messages.try_recv() {
                if let MessageHookNotification::CreateContextRpc(context) = message {
                    capture_frames.push(context.capture_frames);
                }
            }
        }

        assert_eq!(capture_frames, [false, false, true]);
    });
}

/// Game frames arrive closer together than the runtime's 16 ms output interval, as at 60 frames a second.
#[test]
fn should_count_each_game_frame_of_grey_hack_once() {
    run(async {
        let hook = start_game_hook_with_paced_updates(Duration::from_millis(4), |context_id| {
            let show = CommandBatch::write_commands(&[Command::Show]);

            (1..=40)
                .map(|update| {
                    let print = MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text(&show),
                        replace_text: false,
                        window_pid: 42,
                    });
                    let game_frame = MockMessageHook::create_reply(TerminalFrameRpc {
                        layout_microseconds: Some(0),
                        character_count: Some(0),
                        extension_microseconds: Some(100),
                        command_character_count: Some(10),
                        show_count: Some(1),
                        ..create_game_frame(context_id, update * 4_000, None)
                    });
                    let reply: Reply = Box::new(move |channel| {
                        print(channel);
                        game_frame(channel);
                    });

                    reply
                })
                .collect()
        });
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "performance": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("Game frames: 40 in "), "{text}");
        assert!(
            text.contains(
                "Game frames carried 40 scene frames (`Show` commands): median 1 per game frame, max 1."
            ),
            "{text}"
        );
        assert!(
            text.contains("Grey Hack ran the terminal-extension commands of 40 game frames: "),
            "{text}"
        );
        assert!(!text.contains("several prints"), "{text}");
    });
}

#[test]
fn should_count_the_work_and_the_unseen_scene_frames_of_an_in_game_run_in_game_frames() {
    run(async {
        let hook = start_game_hook_with_updates(|context_id| {
            let shows =
                CommandBatch::write_commands(&[Command::Show, Command::Show, Command::Show]);

            (1..=6_i64)
                .map(|update| {
                    let work = (update != 3 && update != 5).then(|| {
                        MockMessageHook::create_reply(ContextWorkRpc {
                            context_id: context_id.to_owned().into(),
                            work_microseconds: update * 1_000,
                        })
                    });
                    let print = MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text(&shows),
                        replace_text: false,
                        window_pid: 42,
                    });
                    let game_frame = MockMessageHook::create_reply(create_game_frame(
                        context_id,
                        update * 30_000,
                        None,
                    ));
                    let reply: Reply = Box::new(move |channel| {
                        if let Some(work) = work {
                            work(channel);
                        }

                        print(channel);
                        game_frame(channel);
                    });

                    reply
                })
                .collect()
        });
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "performance": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("), 3 of the 5 game frames after the first: median 4.00 ms,"),
            "{text}"
        );
        assert_eq!(
            text.matches("so most frames are never seen").count(),
            1,
            "{text}"
        );
        assert!(
            text.contains("scene frames (`Show` commands) in 0.")
                && text.contains(", but Grey Hack drew 6 game frames ("),
            "{text}"
        );
    });
}

#[test]
fn should_say_that_grey_hack_captured_no_screenshot_of_frames_in_a_long_stretch() {
    run(async {
        let hook = start_game_hook_with_updates(|context_id| {
            (1..=50)
                .map(|update| {
                    let print = MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text(&format!("Frame {update}")),
                        replace_text: true,
                        window_pid: 42,
                    });
                    let game_frame = MockMessageHook::create_reply(create_game_frame(
                        context_id,
                        update * 30_000,
                        (update == 50).then(|| create_png([255, 0, 0])),
                    ));
                    let reply: Reply = Box::new(move |channel| {
                        print(channel);
                        game_frame(channel);
                    });

                    reply
                })
                .collect()
        });
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "performance": true, "frames": { "every_seconds": 1 } }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "Frame images drawn by Grey Hack. Grey Hack's screenshots cover 1 of 50 frames. Grey Hack captured no \
                 screenshot of 49 other frames (the longest time without one from "
            ),
            "{text}"
        );
        assert!(
            text.contains("), so they have no image. Frame times and output cover every frame."),
            "{text}"
        );
        assert!(
            text.contains(
                "\nGrey Hack drew images of 1 of 50 game frames: median 10.0 ms each, max 10.0 ms, on its main \
                 thread, 1% of the run (after each image it skips images for four times its time)."
            ),
            "{text}"
        );
    });
}

#[test]
fn should_name_the_frame_without_an_image_at_a_time_before_the_first_screenshot() {
    run(async {
        let hook = start_game_hook_with_updates(|context_id| {
            (1..=60)
                .map(|update| {
                    let print = MockMessageHook::create_reply(PrintSentClientRpc {
                        zip_output: Bytes::from_text(&format!("Frame {update}")),
                        replace_text: true,
                        window_pid: 42,
                    });
                    let game_frame = MockMessageHook::create_reply(create_game_frame(
                        context_id,
                        update * 30_000,
                        (update == 60).then(|| create_png([255, 0, 0])),
                    ));
                    let reply: Reply = Box::new(move |channel| {
                        print(channel);
                        game_frame(channel);
                    });

                    reply
                })
                .collect()
        });
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "frames": { "at_seconds": [0, 1] } }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "\n\nFrames: none with an image from Grey Hack; times in seconds since the program started.\n0.00 \
                 s is before the first frame, at "
            ),
            "{text}"
        );
        assert!(text.contains("\n1.00 s shows frame #"), "{text}");
        assert!(
            text.contains(" has no image: Grey Hack captured no screenshot of it."),
            "{text}"
        );
        assert!(!text.contains("outside retention"), "{text}");
        assert!(
            text.contains("\nGrey Hack drew images of 1 of 60 game frames: median 10.0 ms each"),
            "{text}"
        );
    });
}

#[test]
fn should_show_times_after_the_last_frame_with_the_end_screenshot_when_the_frame_has_no_image() {
    run(async {
        let hook =
            start_game_hook_with_updates(|context_id| create_stale_frame_updates(context_id, true));
        let text = run_stale_frame_program(hook.port).await;

        assert!(
            text.contains("\n1.60 s, 2.30 s, 2.80 s show the same frame #31."),
            "{text}"
        );
        assert!(text.contains(" #31 "), "{text}");
        assert!(
            text.contains(" has no image of its own; its cell is Grey Hack's screenshot at "),
            "{text}"
        );
        assert!(text.contains("Frame #31 at "), "{text}");
        assert!(!text.contains("#29"), "{text}");
    });
}

#[test]
fn should_name_the_last_frame_without_an_image_when_the_screenshot_repeats_an_earlier_frame() {
    run(async {
        let hook = start_game_hook_with_updates(|context_id| {
            create_stale_frame_updates(context_id, false)
        });
        let text = run_stale_frame_program(hook.port).await;

        assert!(
            text.contains("\n1.60 s, 2.30 s, 2.80 s show the same frame #31."),
            "{text}"
        );
        assert!(text.contains("#31 at "), "{text}");
        assert!(
            text.contains(" no image: Grey Hack captured no screenshot of "),
            "{text}"
        );
        assert!(!text.contains("(screenshot)"), "{text}");
        assert!(!text.contains("#29"), "{text}");
    });
}

#[test]
fn should_note_times_before_the_retained_frames() {
    // `user_input` sends the printed frame, so each response ends a frame.
    let input: Vec<&str> = vec![""; 2100];

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "for i in range(1, 2100)\n\tprint(i)\n\tuser_input\nend for",
                    "input": input,
                    "terminal": "none",
                    "frames": { "every_seconds": 6 }
                }),
            )
            .await;
        let (times, is_times_error) = client
            .call(
                "run",
                json!({
                    "code": "for i in range(1, 2100)\n\tprint(i)\n\tuser_input\nend for",
                    "input": input,
                    "terminal": "none",
                    "frames": { "at_seconds": [0] }
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("are unavailable: only the last 2000 frames are retained."),
            "{text}"
        );
        assert!(!is_times_error, "{times}");
        assert!(
            times.contains(
                "0.00 s is in frames outside retention: only the last 2000 frames are available, the oldest (#101) at "
            ),
            "{times}"
        );
    });
}

#[test]
fn should_use_simulator_images_when_the_game_has_no_graphics_device() {
    run(async {
        let hook = MockMessageHook::start(
            Arc::new(|request| match request {
                MessageHookNotification::HealthCheckRpc(_) => {
                    vec![MockMessageHook::create_reply(StatusRpc {
                        status: true,
                        has_player_client: true,
                        is_single_player: true,
                        plugin_version: PLUGIN_VERSION.into(),
                        game_version: "0.9".into(),
                    })]
                }
                MessageHookNotification::TerminalImageCapabilityRpc(_) => {
                    vec![MockMessageHook::create_reply(TerminalImageSupportRpc {
                        version: 1,
                        graphics_available: false,
                    })]
                }
                MessageHookNotification::CreateContextRpc(request) => {
                    let context_id = request.context_id.to_string();

                    vec![
                        MockMessageHook::create_reply(ContextCreationRpc {
                            context_id: context_id.clone().into(),
                            terminal_pid: 42,
                            streaming_modes: None,
                        }),
                        MockMessageHook::create_reply(PrintSentClientRpc {
                            zip_output: Bytes::from_text("from the game"),
                            replace_text: false,
                            window_pid: 42,
                        }),
                        MockMessageHook::create_reply(ContextCompletionRpc {
                            context_id: context_id.into(),
                            is_failed: false,
                            covered_microseconds: None,
                        }),
                    ]
                }
                _ => Vec::new(),
            }),
            None,
        );
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;

        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "print(\"simulator\")",
                    "in_game": true,
                    "screenshot": true,
                    "performance": true
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_eq!(result["isError"], false, "{text}");
        assert!(text.contains("from the game"), "{text}");
        assert!(
            text.contains(
                "Screenshot drawn by the simulator: Grey Hack runs without a graphics device"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "Frame images drawn by the simulator: Grey Hack runs without a graphics device"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "\nProfiling makes the program's work in this run about 30–40% slower than without `performance` \
                 (45–50% with `line_profile`), as measured in Grey Hack on drawing programs; measure the program's \
                 frame times without it. Grey Hack's game frames are not slowed."
            ),
            "{text}"
        );
        assert_eq!(result["content"][1]["type"], "image");
    });
}

const COVER_NOTE_END: &str = " run; macOS can then slow the game to about one frame per second, which affects frame \
                              times, request times and screenshots. Keep the window visible for measurements.";

#[test]
fn should_note_how_long_the_game_window_was_covered_during_an_in_game_run() {
    run(async {
        let plain_hook = start_game_hook_with_window_cover(200_000, true);
        let profile_hook = start_game_hook_with_window_cover(200_000, true);
        let mut plain_client = Client::connect(ServerOptions {
            allow_game: true,
            port: plain_hook.port,
            ..create_options()
        })
        .await;
        let mut profile_client = Client::connect(ServerOptions {
            allow_game: true,
            port: profile_hook.port,
            ..create_options()
        })
        .await;

        let (plain, is_plain_error) = plain_client
            .call("run", json!({ "code": "print(1)", "in_game": true }))
            .await;
        let (profile, is_profile_error) = profile_client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "performance": true }),
            )
            .await;
        let (before, performance) = profile.split_once("\n\nPerformance:\n").unwrap_or_default();

        assert!(!is_plain_error, "{plain}");
        assert!(
            plain.contains(
                "The program completed.\nGrey Hack's window was covered for 0.2 s of this "
            ),
            "{plain}"
        );
        assert!(plain.contains(COVER_NOTE_END), "{plain}");
        assert!(!is_profile_error, "{profile}");
        assert!(!before.contains("window was covered"), "{profile}");
        assert!(
            performance.contains("\nGrey Hack's window was covered for 0.2 s of this "),
            "{profile}"
        );
    });
}

#[test]
fn should_note_the_covered_game_window_of_a_stopped_in_game_run() {
    run(async {
        let hook = start_game_hook_with_window_cover(400_000, false);
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "timeout_seconds": 1 }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "The program was terminated after 1 seconds.\nGrey Hack's window was covered for 0.4 s of this "
            ),
            "{text}"
        );
        assert!(text.contains(COVER_NOTE_END), "{text}");
    });
}

#[test]
fn should_omit_the_cover_note_while_the_game_window_shows() {
    run(async {
        let hook = start_game_hook_with_window_cover(0, true);
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;

        let (text, is_error) = client
            .call("run", json!({ "code": "print(1)", "in_game": true }))
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("from the game"), "{text}");
        assert!(!text.contains("window was covered"), "{text}");
    });
}

#[test]
fn should_note_the_covered_game_window_after_the_in_game_test_cases() {
    run(async {
        let hook = start_game_hook_with_window_cover(200_000, true);
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "cases": [{ "contains": ["from the game"] }],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("\n\nGrey Hack's window was covered for 0.2 s of these runs' "),
            "{text}"
        );
    });
}

#[test]
fn should_note_output_over_the_limit() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run",
                json!({ "code": "print(\"a\" * 100000)\nprint(\"b\" * 70000)" }),
            )
            .await;

        assert!(
            text.ends_with("\n\nDiagnostics:\nGrey Hack discarded the oldest 10000 characters of output printed between two terminal updates: it sends at most 160000 at once, so print less or wait between prints."),
            "{}",
            &text[text.len().saturating_sub(300)..]
        );
    });
}

#[test]
fn should_run_a_case_with_its_own_features() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result(
                "run_tests",
                json!({
                    "code": "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)",
                    "features": ["terminal-extension"],
                    "cases": [
                        { "name": "extension", "contains": ["available 1"] },
                        {
                            "name": "vanilla",
                            "features": [],
                            "keys": [{ "key": "Enter" }],
                            "keys_from": "first_output",
                            "contains": ["available 0"],
                        },
                    ],
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");
        assert!(text.starts_with("2 of 2 cases passed."), "{text}");
    });
}

#[test]
fn should_test_a_program_over_several_cases() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let result = client
            .call_for_result(
                "run_tests",
                json!({
                    "code": "print(\"hi \" + params[0])",
                    "cases": [
                        { "name": "greets", "params": ["a"], "expected_output": "hi a\n" },
                        { "params": ["b"], "expected_output": "hi c", "contains": ["zz"] },
                        { "params": [], "expected_exit": "crash" },
                    ],
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert_ne!(result["isError"], true, "{text}");
        assert_eq!(
            result["content"]
                .as_array()
                .and_then(|contents| contents.last())
                .expect("world")["text"],
            "World: seed \"test\" (shared)."
        );
        assert_eq!(
            text,
            "2 of 3 cases passed.\n\nPASS 1 \"greets\"\nFAIL 2\n  The output differs at line 1: expected \"hi c\", got \"hi b\".\n  The terminal doesn't contain \"zz\".\n  Terminal:\n  hi b\nPASS 3"
        );
    });
}

#[test]
fn should_fail_a_case_of_any_exit_that_times_out() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "m = {}\nif params[0] == \"crash\" then print(m[\"a\"])\nprint(\"start\")\nwhile params[0] == \"hang\"\n  wait(0.1)\nend while",
                    "timeout_seconds": 1,
                    "cases": [
                        { "name": "completion", "params": ["done"], "expected_exit": "any" },
                        { "name": "crash", "params": ["crash"], "expected_exit": "any" },
                        { "name": "timeout", "params": ["hang"], "expected_exit": "any", "contains": ["start"] },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with(
                "2 of 3 cases passed.\n\nPASS 1 \"completion\"\nPASS 2 \"crash\"\nFAIL 3 \"timeout\"\n  The program \
                 was terminated after 1 seconds.\n"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_show_case_terminal_on_pass_on_request() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"hi \" + params[0])",
                    "cases": [{ "params": ["a"], "contains": ["hi"] }],
                    "terminal_on_pass": true,
                }),
            )
            .await;

        assert!(
            text.starts_with("1 of 1 cases passed.\n\nPASS 1\n  Terminal:\n  hi a"),
            "{text}"
        );
    });
}

#[test]
fn should_report_the_last_game_response_after_a_hook_timeout() {
    run(async {
        let mut hook = MockMessageHook::start(
            Arc::new(|request| match request {
                MessageHookNotification::HealthCheckRpc(_) => {
                    vec![MockMessageHook::create_reply(StatusRpc {
                        status: true,
                        has_player_client: true,
                        is_single_player: true,
                        plugin_version: PLUGIN_VERSION.into(),
                        game_version: "0.9".into(),
                    })]
                }
                MessageHookNotification::CreateContextRpc(request) => {
                    let context_id = request.context_id.to_string();

                    vec![
                        MockMessageHook::create_reply(ContextCreationRpc {
                            context_id: context_id.clone().into(),
                            terminal_pid: 42,
                            streaming_modes: None,
                        }),
                        MockMessageHook::create_reply(ContextCompletionRpc {
                            context_id: context_id.into(),
                            is_failed: false,
                            covered_microseconds: None,
                        }),
                    ]
                }
                _ => Vec::new(),
            }),
            None,
        );
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (first_response, is_first_error) = client
            .call("run", json!({ "code": "print(1)", "in_game": true }))
            .await;

        hook.close_event().await;

        let result = client
            .call_for_result("run", json!({ "code": "print(1)", "in_game": true }))
            .await;
        let second_response = result["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|content| content["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");

        assert!(!is_first_error, "{first_response}");
        assert_eq!(result["isError"], true, "{second_response}");
        assert!(
            second_response.contains("The message hook last responded to this server 0 min "),
            "{second_response}"
        );
        assert!(second_response.contains("for `run`"), "{second_response}");
    });
}

#[test]
fn should_apply_the_case_terminal_option() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, _) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"hi \" + params[0])",
                    "cases": [
                        { "params": ["a"], "contains": ["nope"], "terminal": "none" },
                        { "params": ["b"], "contains": ["nope"] },
                    ],
                }),
            )
            .await;

        assert!(!text.contains("hi a"), "{text}");
        assert!(text.contains("  Terminal:\n  hi b"), "{text}");
    });
}

#[test]
fn should_write_project_assets_for_code_only_on_request() {
    let folder = create_project_from_files(
        "snippet-assets",
        &[
            (
                "greybel.json",
                r#"{"entries": ["main.src"], "build": {"assets": {"files": ["data/*.txt"], "ingameFolder": "/home/snippet"}}}"#,
            ),
            ("main.src", "print(1)"),
            ("data/a.txt", "a"),
        ],
    );
    let code = "print(typeof(get_shell.host_computer.File(\"/home/snippet\")))";
    let (without, with) = run_in_current_directory(&folder, async {
        let mut client = Client::connect(create_options()).await;
        let (without, _) = client.call("run", json!({ "code": code })).await;
        let (with, _) = client
            .call("run", json!({ "code": code, "assets": true }))
            .await;

        (without, with)
    });

    assert!(!without.contains("Assets: "), "{without}");
    assert!(with.contains("Assets: 1 written"), "{with}");
}

#[test]
fn should_not_touch_world_assets_for_code_without_assets() {
    let folder = create_pack_project("pack-snippet");
    let code = "print(typeof(get_shell.host_computer.File(\"/home/pack/data/a.txt\")))";
    let texts = run_in_current_directory(&folder, async {
        let mut client = Client::connect(create_options()).await;
        let mut texts = Vec::new();

        for assets in [true, false, true] {
            let (text, _) = client
                .call("run", json!({ "code": code, "assets": assets }))
                .await;

            texts.push(text);
        }

        texts
    });

    assert!(texts[0].contains("Assets: 2 written"), "{}", texts[0]);
    assert!(!texts[1].contains("Assets: "), "{}", texts[1]);
    assert!(texts[1].contains("Terminal:\nfile\n"), "{}", texts[1]);
    assert!(
        texts[2].contains("Assets: 0 written, 2 unchanged, 0 deleted."),
        "{}",
        texts[2]
    );
}

#[test]
fn should_run_a_project_with_the_build_pack_modules_of_its_current_files() {
    let folder = create_pack_project("pack-run");
    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (first, _) = client.call("run", json!({ "project": project })).await;

        std::fs::write(folder.join("art/b.png"), create_png([0, 0, 255])).expect("writes");

        let (after_addition, _) = client.call("run", json!({ "project": project })).await;

        std::fs::remove_file(folder.join("art/a.png")).expect("removes");

        let (after_removal, _) = client.call("run", json!({ "project": project })).await;

        assert!(first.contains("Terminal:\nart/a.png 1\n"), "{first}");
        assert!(
            first.contains(
                "The build.pack module art.src doesn't match its entry's files; the run used the module they \
                 generate now, which a build writes to the project."
            ),
            "{first}"
        );
        assert!(
            after_addition.contains("Terminal:\nart/a.png 1\nart/b.png 2\n"),
            "{after_addition}"
        );
        assert!(
            after_removal.contains("Terminal:\nart/b.png 1\n"),
            "{after_removal}"
        );
    });
}

#[test]
fn should_list_the_image_ids_of_a_pack_that_its_image_offset_shifts() {
    let project = create_sprite_pack_project("pack-sprite")
        .display()
        .to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call("run", json!({ "project": project, "commands": true }))
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("\nTerminal:\nfailures: 0\n"), "{text}");
        assert!(
            text.contains(
                "\n- image_offset first: 2\n- image image=2 width=1 height=1 pixels=[0]\n- image image=3 width=2 \
                 height=1 pixels=[1, 0]\n"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_count_a_packed_upload_as_its_printed_characters() {
    let folder = create_project_from_files(
        "pack-size",
        &[
            (
                "greybel.json",
                r#"{"entries": ["main.src"], "build": {"pack": [{"files": ["art/*.png"], "palette": "palette.txt", "output": "art.pak", "module": "art.src"}]}, "run": {"user": "Root"}}"#,
            ),
            (
                "main.src",
                "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\n#import art from \"art.src\"\ngreybel.init\nscene.palette(art.PALETTE)\nprint(greybel.upload(art).is_applied)",
            ),
            (
                "art.src",
                "// Generated by greybel pack from build.pack \"art.pak\"; edit greybel.json instead.\nexport const FILES = []\nexport const IMAGES = {}\n",
            ),
            ("palette.txt", "ff0000"),
        ],
    );

    std::fs::create_dir_all(folder.join("art")).expect("creates the folder");
    for index in 0..20 {
        std::fs::write(
            folder.join(format!("art/row{index}.png")),
            create_row_png(&[[255, 0, 0]; 1000]),
        )
        .expect("writes");
    }

    let project = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "project": project, "performance": true, "commands": true }),
            )
            .await;

        let read_number = |prefix: &str| -> usize {
            let start = text.find(prefix).expect("the line") + prefix.len();

            text[start..]
                .split(|character: char| !character.is_ascii_digit())
                .next()
                .and_then(|number| number.parse().ok())
                .expect("a number")
        };

        // The 20 images have 20,000 pixels; their upload file is about 100 characters.
        assert!(!is_error, "{text}");
        assert!(text.contains("Terminal:\n1\n"), "{text}");
        assert!(read_number("Output per frame: median ") < 1000, "{text}");
        assert!(
            text.contains("; Grey Hack retains 160000 per batch.")
                && read_number("characters, max ") < 1000,
            "{text}"
        );
        assert!(read_number("lines of ") < 1000, "{text}");
        assert!(
            text.contains("characters; begin 1, commit 1, image 20, image_offset 1, palette 1."),
            "{text}"
        );
    });
}

#[test]
fn should_note_a_differing_build_pack_module_once_per_content() {
    let folder = create_pack_project("pack-note");
    let project = folder.display().to_string();
    let note = "The build.pack module art.src doesn't match its entry's files";

    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut call = async |tool: &str, arguments: serde_json::Value| {
            let (text, is_error) = client.call(tool, arguments).await;

            assert!(!is_error, "{text}");

            text.matches(note).count()
        };
        let single = json!({ "project": project });
        let group = json!({ "programs": [{ "project": project }, { "project": project }] });
        let tests = json!({ "project": project, "cases": [{ "contains": ["art/"] }] });

        let first = call("run", single.clone()).await;
        let second = call("run", single.clone()).await;
        let session = call("session_start", single.clone()).await;
        let programs = call("run", group.clone()).await;
        let cases = call("run_tests", tests.clone()).await;

        std::fs::write(folder.join("art/b.png"), create_png([0, 0, 255])).expect("writes");

        let programs_after_addition = call("run", group.clone()).await;
        let session_after_addition = call("session_start", single.clone()).await;
        let cases_after_addition = call("run_tests", tests.clone()).await;

        std::fs::remove_file(folder.join("art/a.png")).expect("removes");

        let cases_after_removal = call("run_tests", tests).await;
        let run_after_removal = call("run", single.clone()).await;

        std::fs::write(folder.join("art/c.png"), create_png([255, 0, 0])).expect("writes");

        let session_after_change = call("session_start", single.clone()).await;
        let run_after_change = call("run", single).await;

        assert_eq!((first, second, session, programs, cases), (1, 0, 0, 0, 0));
        assert_eq!(
            (
                programs_after_addition,
                session_after_addition,
                cases_after_addition
            ),
            (1, 0, 0)
        );
        assert_eq!((cases_after_removal, run_after_removal), (1, 0));
        assert_eq!((session_after_change, run_after_change), (1, 0));
    });
}

#[test]
fn should_run_code_in_a_project_with_imports_and_assets() {
    let folder = create_project_from_files(
        "project-snippet",
        &[
            (
                "greybel.json",
                r#"{"entries": ["src/main.src", "tools/other.src"], "build": {"assets": {"files": ["data/*.txt"], "ingameFolder": "/home/snippet"}}, "run": {"params": ["project"]}}"#,
            ),
            ("src/main.src", "print(\"entry\")"),
            (
                "src/lib.src",
                "projectValue = function\n return \"import\"\nend function",
            ),
            (
                "src/nested/relative.src",
                "relativeValue = function\n return \"relative\"\nend function",
            ),
            (
                "root.src",
                "rootValue = function\n return \"absolute\"\nend function",
            ),
            ("tools/other.src", "print(\"other\")"),
            ("data/a.txt", "asset"),
        ],
    );
    let code = [
        "import_code(\"lib.src\")",
        "import_code(\"nested/relative.src\")",
        "import_code(\"/root.src\")",
        "asset = get_shell.host_computer.File(#envar ASSET_FOLDER + \"data/a.txt\").get_content",
        "print(projectValue + \" \" + relativeValue + \" \" + rootValue + \" \" + asset + \" \" + params[0])",
    ]
    .join("\n");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": code, "project": folder.display().to_string() }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("Assets: 1 written"), "{text}");
        assert!(
            text.contains("Terminal:\nimport relative absolute asset project\n"),
            "{text}"
        );
    });
}

#[test]
fn should_save_terminal_text_and_reduce_screenshots() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-text-{}", std::process::id()));

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(\"<color=#f00>red</color> \" + \"x\" * 300)",
                    "text_path": folder.join("terminal.txt").display().to_string(),
                    "screenshot_path": folder.join("small.png").display().to_string(),
                    "window_width": 400,
                    "window_height": 120,
                    "scale": 0.5,
                    "images": "saved"
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(
            std::fs::read_to_string(folder.join("terminal.txt")).expect("the saved text"),
            format!("<color=#f00>red</color> {}\n", "x".repeat(300))
        );

        let png = read_complete_png(&folder.join("small.png"));

        assert_eq!(
            u32::from_be_bytes(png[16..20].try_into().expect("width")),
            200
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_size_the_terminal_window_of_test_cases() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-case-window-{}", std::process::id()));
    let code = "#import greybel from \"greybel:util\"\n#import term from \"greybel:terminal\"\ngreybel.init\nsize = \
                term.size\nprint(\"size \" + size.width + \"x\" + size.height)\nprint(\"x\" * 150)";
    let case = |name: &str, window_width: Option<u16>| {
        let mut case = json!({
            "name": name,
            "screenshot_path": folder.join(format!("{name}.png")).display().to_string(),
        });

        if let Some(width) = window_width {
            case["window_width"] = json!(width);
        }

        case
    };
    let find_case = |text: &str, name: &str| -> String {
        let start = text.find(&format!("\"{name}\"")).unwrap_or(text.len());
        let part = &text[start..];
        let end = ["\nPASS ", "\nFAIL "]
            .iter()
            .filter_map(|label| part.find(label))
            .min()
            .unwrap_or(part.len());

        part[..end].to_owned()
    };

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (default, is_default_error) = client
            .call(
                "run_tests",
                json!({
                    "code": code,
                    "cases": [case("narrow", None), case("wide", Some(2400))],
                    "terminal_on_pass": true,
                }),
            )
            .await;
        let (call, is_call_error) = client
            .call(
                "run_tests",
                json!({
                    "code": code,
                    "window_width": 2400,
                    "cases": [case("wide", None), case("narrow", Some(1000))],
                    "terminal_on_pass": true,
                }),
            )
            .await;

        assert!(!is_default_error, "{default}");
        assert!(!is_call_error, "{call}");

        for text in [&default, &call] {
            let narrow = find_case(text, "narrow");
            let wide = find_case(text, "wide");

            assert!(narrow.contains("size 1000x600"), "{text}");
            assert!(narrow.contains("wraps"), "{text}");
            assert!(wide.contains("size 2400x600"), "{text}");
            assert!(!wide.contains("wraps"), "{text}");
        }
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_show_the_terminal_tail_for_a_case_failure() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "for i in range(1, 30)\nprint(\"line \" + i)\nend for",
                    "cases": [{ "contains": ["not printed"] }],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("... 10 earlier lines omitted"), "{text}");
        assert!(text.contains("  line 20"), "{text}");
        assert!(text.contains("  line 30"), "{text}");
        assert!(!text.contains("  line 9\n"), "{text}");
    });
}

#[test]
fn should_omit_glyph_art_by_default() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (picture, is_picture_error) = client
            .call(
                "run",
                json!({ "code": "for i in range(1, 10)\n  print(\"██▓▓\")\nend for\nprint(\"score 7\")" }),
            )
            .await;
        let (art, is_art_error) = client
            .call(
                "run",
                json!({ "code": "print(\"/\\\")\nprint(\"\\/\")\nprint(\"done\")" }),
            )
            .await;

        assert!(!is_picture_error, "{picture}");
        assert!(picture.contains("score 7"), "{picture}");
        assert!(!picture.contains("██▓▓"), "{picture}");
        assert!(
            picture.contains(
                "(10 lines without letters or digits excluded; `terminal: \"full\"` shows them)"
            ),
            "{picture}"
        );
        assert!(!is_art_error, "{art}");
        assert!(art.contains("/\\\n\\/\ndone"), "{art}");
    });
}

#[test]
fn should_omit_cut_rich_text_lines_by_default() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "for i in range(1, 10)\n  print(\"<color=#ff0000\" + \"██\")\nend for\nprint(\"score 7\")";
        let (text, is_error) = client.call("run", json!({ "code": code })).await;
        let terminal = text.split("\n\nDiagnostics:").next().unwrap_or(&text);

        assert!(!is_error, "{text}");
        assert!(terminal.contains("score 7"), "{terminal}");
        assert!(!terminal.contains("<color=#ff0000"), "{terminal}");
        assert!(
            terminal.contains("10 lines without letters or digits excluded"),
            "{terminal}"
        );
    });
}

#[test]
fn should_show_only_readable_lines_for_a_case_failure() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"███ ▓▓\")\nprint(\"score 7\")\nprint(\"── ──\")",
                    "cases": [{ "contains": ["not printed"] }],
                    "terminal": "text",
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("  score 7"), "{text}");
        assert!(!text.contains("███"), "{text}");
        assert!(
            text.contains("(2 lines without letters or digits excluded)"),
            "{text}"
        );
    });
}

#[test]
fn should_read_cases_from_a_file() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-cases-{}", std::process::id()));
    let list = folder.join("list.json");
    let request = folder.join("request.json");
    let invalid_case_path = folder.join("misspelled.json");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(&list, r#"[{ "params": ["a"], "expected_output": "hi a" }]"#).expect("writes");
    std::fs::write(
        &request,
        r#"{ "cases": [{ "params": ["b"], "contains": ["hi b"] }] }"#,
    )
    .expect("writes");
    std::fs::write(
        &invalid_case_path,
        r#"[{ "params": ["c"], "contain": ["hi c"] }]"#,
    )
    .expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut call = async |path: &std::path::Path, cases: serde_json::Value| {
            client
                .call(
                    "run_tests",
                    json!({
                        "code": "print(\"hi \" + params[0])",
                        "cases_path": path.display().to_string(),
                        "cases": cases,
                    }),
                )
                .await
                .0
        };

        let list_result = call(&list, json!([{ "params": ["z"], "contains": ["hi z"] }])).await;
        let request_result = call(&request, json!([])).await;
        let invalid_file_result = call(&invalid_case_path, json!([])).await;

        assert_eq!(
            (
                list_result.as_str(),
                request_result.as_str(),
                invalid_file_result.starts_with(&format!(
                    "The cases of {} can't be read: `cases[0].contain` isn't a parameter; `cases[0]` takes",
                    invalid_case_path.display()
                ))
            ),
            (
                "2 of 2 cases passed.\n\nPASS 1\nPASS 2",
                "1 of 1 cases passed.\n\nPASS 1",
                true
            ),
            "{invalid_file_result}"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_label_frames_that_show_nothing_as_empty() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"\")\nwait(0.2)\nprint(\"drawn\", true)";

        let (text, is_error) = client
            .call("run", json!({ "code": code, "frames": { "count": 2 } }))
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("s (empty) #2"), "{text}");
        assert!(text.contains("Frames marked empty show no text"), "{text}");
    });
}

#[test]
fn should_check_numbers_in_the_terminal_against_ranges() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"walked 12.5 units\")\nprint(\"walked 40.5 units, fps -3\")",
                    "cases": [
                        { "name": "in range", "numbers": [{ "after": "walked ", "min": 32, "max": 50 }, { "after": "fps ", "max": 0 }] },
                        { "name": "below", "numbers": [{ "after": "walked ", "min": 41 }] },
                        { "name": "missing", "numbers": [{ "after": "speed ", "min": 1 }, { "after": "units", "min": 1 }] },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("1 of 3 cases passed."), "{text}");
        assert!(text.contains("PASS 1 \"in range\""), "{text}");
        assert!(
            text.contains("The number after \"walked \" is 40.5, below the minimum 41."),
            "{text}"
        );
        assert!(
            text.contains("The terminal doesn't contain \"speed \"."),
            "{text}"
        );
        assert!(
            text.contains("The terminal has no number after \"units\"."),
            "{text}"
        );
    });
}

#[test]
fn should_save_and_compare_a_screenshot_per_case() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-case-captures-{}", std::process::id()));

    std::fs::create_dir_all(&folder).expect("creates the folder");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let first = folder.join("first.png");
        let second = folder.join("second.png");
        let comparison = folder.join("comparison.png");

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"<color=#ff0000>\" + params[0])",
                    "cases": [
                        { "params": ["one"], "screenshot_path": first.display().to_string() },
                        {
                            "params": ["two"],
                            "screenshot_path": second.display().to_string(),
                            "compare_image": first.display().to_string(),
                            "compare_path": comparison.display().to_string(),
                        },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("2 of 2 cases passed."), "{text}");
        assert!(
            first.is_file() && second.is_file() && comparison.is_file(),
            "{text}"
        );
        assert!(
            text.contains(&format!("Saved the screenshot to {}", second.display())),
            "{text}"
        );
        assert!(text.contains("Saved the comparison image to"), "{text}");
        assert!(!text.contains("Notes:"), "{text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_resolve_case_paths_against_the_cases_file() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-case-paths-{}", std::process::id()));
    let tests = folder.join("tests");
    let list = tests.join("cases.json");

    std::fs::create_dir_all(&tests).expect("creates the folders");
    std::fs::write(folder.join("logic.src"), "print(\"logic\")").expect("writes");
    std::fs::write(
        &list,
        r#"[{ "name": "logic", "path": "../logic.src", "expected_output": "logic" }]"#,
    )
    .expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({ "cases_path": list.display().to_string() }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("1 of 1 cases passed."), "{text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_let_inline_and_file_cases_override_the_global_timeout() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-case-timeouts-{}", std::process::id()));
    let list = folder.join("list.json");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(
        &list,
        r#"{"cases": [
            { "name": "file override", "timeout_seconds": 1, "expected_output": "done" },
            { "name": "file default", "expected_output": "done" }
        ]}"#,
    )
    .expect("writes");

    // The program outlasts the global timeout by far, since its timer can fire 60 ms late on Windows.
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "wait(0.5)\nprint(\"done\")",
                    "timeout_seconds": 0.05,
                    "cases_path": list.display().to_string(),
                    "cases": [
                        { "name": "inline override", "timeout_seconds": 1, "expected_output": "done" }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("2 of 3 cases passed."), "{text}");
        assert!(text.contains("PASS 1 \"file override\""), "{text}");
        assert!(
            text.contains(
                "FAIL 2 \"file default\"\n  The program was terminated after 0.05 seconds."
            ),
            "{text}"
        );
        assert!(text.contains("PASS 3 \"inline override\""), "{text}");
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_run_programs_in_one_world() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "programs": [
                        { "name": "writer", "code": "computer = get_shell.host_computer\ncomputer.touch(home_dir, \"note.txt\")\ncomputer.File(home_dir + \"/note.txt\").set_content(\"hello\")" },
                        { "name": "reader", "code": "print(get_shell.host_computer.File(home_dir + \"/note.txt\").get_content)", "start_delay_seconds": 1 },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(
            text,
            "Program 1 \"writer\": The program completed.\nTerminal:\n\n\nProgram 2 \"reader\": The program completed.\nTerminal:\nhello\n"
        );
    });
}

#[test]
fn should_report_breakpoint_resolution_and_reachability() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"first\")\nif false then\n  // hidden comment\n  print(\"hidden\")\nend if\nprint(\"last\")";

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": code, "breakpoints": [{ "line": 3 }, { "line": 4 }, { "line": 0 }, { "line": 99 }] }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("The program didn't stop."), "{text}");
        assert!(
            text.contains(
                "Breakpoint code.src:3 resolved to a statement at code.src:4 and was never reached."
            ),
            "{text}"
        );
        assert!(
            text.contains("Breakpoint code.src:4 resolved to a statement and was never reached."),
            "{text}"
        );
        assert!(text.contains("Breakpoint code.src:0 can't stop:"), "{text}");
        assert!(
            text.contains("Breakpoint code.src:99 can't stop:"),
            "{text}"
        );
    });
}

#[test]
fn should_count_the_reaches_and_hits_of_breakpoints_with_conditions() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "polled = []\nfor i in range(1, 53)\n  x = i\nend for\nfor i in range(1, 4)\n  y = i\nend for\nz = 1";

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": code, "breakpoints": [
                    { "line": 3, "condition": "polled.len > 0" },
                    { "line": 6, "condition": "i % 2 == 0" },
                    { "line": 8 }
                ] }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "Breakpoint code.src:3 was reached 53 times; its condition polled.len > 0 was never true."
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "Breakpoint code.src:6 was reached 4 times; its condition i % 2 == 0 was true 2 times."
            ),
            "{text}"
        );
        assert!(
            text.contains("Breakpoint code.src:8 was reached 1 times."),
            "{text}"
        );
        assert!(!text.contains("never reached"), "{text}");

        let (text, _) = client
            .call(
                "run",
                json!({ "code": code, "breakpoints": [{ "line": 3, "condition": "polled.len > 0" }] }),
            )
            .await;

        assert_eq!(
            text.lines().take(2).collect::<Vec<_>>(),
            [
                "The program didn't stop.",
                "Breakpoint code.src:3 was reached 53 times; its condition polled.len > 0 was never true."
            ],
            "{text}"
        );
    });
}

#[test]
fn should_refuse_fields_of_one_program_with_programs() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let programs = json!([{ "code": "print(1)" }, { "code": "print(2)" }]);
        let mut replies = Vec::new();

        for extra in [
            json!({ "code": "print(3)" }),
            json!({ "input": ["a"] }),
            json!({ "breakpoints": [{ "line": 1 }] }),
            json!({}),
        ] {
            let mut request = json!({ "programs": programs });

            request
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            replies.push(client.call("run", request).await);
        }

        let one_program_result = client
            .call("run", json!({ "programs": [{ "code": "print(1)" }] }))
            .await;

        assert_eq!(
            replies[0],
            (
                "Give either one program (`code`, `path` or `project`) or `programs`.".to_owned(),
                true
            )
        );
        assert_eq!(
            replies[1],
            (
                "`input` belongs to each of `programs`; give it there.".to_owned(),
                true
            )
        );
        assert_eq!(
            replies[2],
            (
                "`breakpoints` takes one program, not `programs`.".to_owned(),
                true
            )
        );
        assert!(!replies[3].1, "{}", replies[3].0);
        assert_eq!(
            one_program_result,
            ("Provide from 2 to 8 `programs`.".to_owned(), true)
        );
    });
}

#[test]
fn should_match_grey_hack_poll_input_key_semantics() {
    // The polls are 1 s apart from 0.5 s after "ready", and each key change falls between two of them: at least 0.2 s
    // away from a poll after six waits that each overshoot by up to 50 ms, as Windows' timers do under load.
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(\"ready\")\nwait(0.5)\npolls = []\nfor i in range(1, 7)\n  polls.push(poll_input)\n  wait(1)\nend for\nprint(\"polled \" + polls.join(\",\"))\nprint(\"pressed \" + user_input(\"\", false, true))",
                    "keys": [
                        { "key": "d", "duration_seconds": 3.0 },
                        { "key": "x", "at_seconds": 0.8 },
                        { "key": "y", "at_seconds": 1.0 },
                        { "key": "s", "at_seconds": 4.0, "duration_seconds": 2.0 },
                        { "key": "UpArrow", "at_seconds": 8.0 },
                    ],
                    "keys_from": { "output": "ready" },
                }),
            )
            .await;
        let (unknown_key_error, is_unknown_key_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "keys": [{ "key": "Hyper" }] }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("polled d,y,,,s,s,\n"), "{text}");
        assert!(text.contains("pressed UpArrow"), "{text}");
        assert!(is_unknown_key_error, "{unknown_key_error}");
        assert_eq!(
            unknown_key_error,
            "Unknown key name \"Hyper\"; see the description of `keys`."
        );
    });
}

#[test]
fn should_report_overlapping_key_downs_after_greybel_init() {
    // Each key change is 1 s away from the next, so samples every 0.1 s see each state.
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "greybel.init",
            "states = []",
            "last = \"-\"",
            "start = time",
            "while time - start < 5",
            "\ttext = greybel.active_keys.join(\"+\")",
            "\tif text != last then",
            "\t\tstates.push(\"[\" + text + \"]\")",
            "\t\tlast = text",
            "\tend if",
            "\twait(0.1)",
            "end while",
            "print(\"states \" + states.join(\",\"))",
        ]
        .join("\n");

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "keys": [
                        { "key": "w", "at_seconds": 1.0, "duration_seconds": 3.0 },
                        { "key": "LeftArrow", "at_seconds": 2.0, "duration_seconds": 1.0 },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("states [],[w],[w+LeftArrow],[w],[]\n"),
            "{text}"
        );
    });
}

#[test]
fn should_repeat_a_key_at_each_interval() {
    // Each poll is 0.3 s away from a press, since Windows' timers overshoot each wait by up to 16 ms.
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "polls = []\nfor i in range(1, 6)\n  wait(0.3)\n  polls.push(poll_input)\n  wait(0.3)\nend for\nprint(\"polled \" + polls.join(\",\"))",
                    "keys": [{ "key": "w", "repeat_seconds": 1.2, "until_seconds": 3.0 }],
                }),
            )
            .await;
        let (repeat_error, is_repeat_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "keys": [{ "key": "w", "repeat_seconds": 0.5 }] }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("polled w,,w,,w,\n"), "{text}");
        assert!(is_repeat_error, "{repeat_error}");
        assert!(
            repeat_error.starts_with(
                "Key \"w\" repeats with `repeat_seconds` and `until_seconds` together"
            ),
            "{repeat_error}"
        );
    });
}

#[test]
fn should_deliver_keys_by_poll_number() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "polls = []\nfor i in range(1, 8)\n  polls.push(poll_input)\n  polls.push(poll_input)\n  wait(0.26)\nend for\nprint(\"polled \" + polls.join(\",\"))";

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": code, "keys": [{ "key": "a", "at_poll": 2 }, { "key": "LeftArrow", "at_poll": 4, "polls": 3 }] }),
            )
            .await;
        let (poll_error, is_poll_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "keys": [{ "key": "a", "at_poll": 1, "at_seconds": 0.5 }] }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("polled ,,a,,,,LeftArrow,,LeftArrow,,LeftArrow,,,,,\n"),
            "{text}"
        );
        assert!(is_poll_error, "{poll_error}");
        assert!(
            poll_error.starts_with("Key \"a\" uses `at_poll` from 1"),
            "{poll_error}"
        );
    });
}

#[test]
fn should_report_an_at_poll_key_as_active_from_its_first_to_its_last_poll() {
    // Reading polls are 0.25 s apart, so `RightArrow` is down from about 0.5 s to 1.25 s and `a` is pressed at 2 s.
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "greybel.init",
            "states = []",
            "presses = []",
            "last = \"-\"",
            "start = time",
            "while time - start < 2.6",
            "\tgreybel.update",
            "\ttext = greybel.active_keys.join(\"+\")",
            "\tif text != last then",
            "\t\tstates.push(\"[\" + text + \"]\")",
            "\t\tlast = text",
            "\tend if",
            "\tfor press in greybel.key_history",
            "\t\tpresses.push(press.key)",
            "\tend for",
            "\twait(0.02)",
            "end while",
            "print(\"states \" + states.join(\",\"))",
            "print(\"presses \" + presses.join(\",\"))",
        ]
        .join("\n");

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "keys": [
                        { "key": "RightArrow", "at_poll": 3, "polls": 4 },
                        { "key": "a", "at_poll": 9 },
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("states [],[RightArrow],[],[a],[]\n"),
            "{text}"
        );
        assert!(text.contains("presses RightArrow,a\n"), "{text}");
    });
}

#[test]
fn should_not_repeat_a_continuous_key_for_any_key_user_input() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(\"[\" + user_input(\"\", false, true, false, false) + \"]\")\nprint(\"[\" + user_input(\"\", false, true, false, false) + \"]\")",
                    "keys": [{ "key": "d", "duration_seconds": 1.4 }],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("Terminal:\nd\n[d]\n[]\n"), "{text}");
    });
}

#[test]
fn should_treat_blank_optional_fields_as_absent_and_report_source_in_path() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut texts = Vec::new();

        for arguments in [
            json!({ "code": "print 1", "path": "", "profile": "", "seed": " " }),
            json!({ "code": "print 1", "path": "main.src" }),
            json!({ "code": "", "path": null }),
            json!({ "path": "print(\"hi\")\nprint(\"there\")" }),
            json!({ "path": "experiments/some/long/folder/name/that/is/missing.src" }),
        ] {
            texts.push(client.call("run", arguments).await);
        }

        assert_eq!(
            texts,
            [
                ("The program completed.\n\nTerminal:\n1\n".to_owned(), false),
                (
                    "Provide `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); `code` may be combined with `project`, but `code` and `path` were given."
                        .to_owned(),
                    true
                ),
                (
                    "Provide `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); none was given and the current folder has no greybel.json."
                        .to_owned(),
                    true
                ),
                (
                    "There is no file at `print(\"hi\")...`. Source code goes in `code`; `path` names a file."
                        .to_owned(),
                    true
                ),
                (
                    format!(
                        "There is no file at {}.",
                        std::env::current_dir()
                            .expect("a current folder")
                            .join(
                                "experiments/some/long/folder/name/that/is/missing.src"
                                    .split('/')
                                    .collect::<PathBuf>()
                            )
                            .display()
                    ),
                    true
                ),
            ]
        );
    });
}

#[test]
fn should_ignore_overlaps_of_explicit_lines() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"aa<pos=0>bb\")\nprint(\"cc<pos=0>dd\")\nprint(\"ee<pos=0>ff\")";

        let (text, _) = client
            .call(
                "run",
                json!({ "code": code, "report": "summary", "ignore_overlaps": [{ "first": 1 }, { "first": 3, "last": 3 }] }),
            )
            .await;

        assert!(text.contains("Line 2: 'd' over 'c'"), "{text}");
        assert!(!text.contains("Line 1: 'b'"), "{text}");
        assert!(!text.contains("Line 3: 'f'"), "{text}");
    });
}

#[test]
fn should_summarize_the_terminal_and_save_the_screenshot() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-screenshot-{}", std::process::id()));
    let path = folder.join("frames").join("last.png");
    let _ = std::fs::remove_dir_all(&folder);

    run(async {
        let mut client = Client::connect(create_options()).await;

        let result = client
            .call_for_result(
                "run",
                json!({
                    "code": "print(\"ab<pos=0>cd\")",
                    "report": "summary",
                    "ignore_overlaps": true,
                    "screenshot_path": path.display().to_string(),
                    "images": "saved"
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert!(
            text.ends_with(&format!(
                "\n\nSummary:\n2 printed lines, shown as 2 terminal lines in 2 rows. The widest printed line has 4 \
                 visible characters (1% of the 256 allowed before Grey Hack splits a line); the most tag characters \
                 in one printed line are 7 (0% of the 2048 allowed before Grey Hack splits a line); 11 characters in total.\nLine 1: drawn \
                 height 18.56 px; Grey Hack minimum line height 24 px; gap 5.44 px; fill row count 2 at row height \
                 20.78 px, each with a visible character.\n\nNotes:\nSaved the screenshot to {}.",
                path.display()
            )),
            "{text}"
        );
        assert!(
            result["content"]
                .as_array()
                .is_some_and(|contents| contents.iter().all(|content| content["type"] != "image"))
        );
        read_complete_png(&path);
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_exclude_wait_time_from_work_per_frame() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "for i in range(1, 5)\nprint(\"frame \" + i, true)\nwait(0.3)\nend for";
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": code, "performance": true, "terminal": "none" }),
            )
            .await;

        assert!(!is_error, "{text}");

        let median = text
            .split("frames after the first: median ")
            .nth(1)
            .and_then(|suffix| suffix.split(" ms").next())
            .and_then(|value| value.parse::<f64>().ok())
            .expect("work per frame");

        assert!(median < 100.0, "{text}");
        assert!(text.contains("interval median 0.3"), "{text}");
    });
}

#[test]
fn should_show_frames_and_performance() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "for i in range(1, 4)\n  print(\"frame \" + i, true)\n  wait(0.3)\nend for";

        let sheet = client
            .call_for_result(
                "run",
                json!({ "code": code, "frames": { "count": 3, "folder": folder.display().to_string() }, "performance": true, "images": "saved" }),
            )
            .await;
        let separate_result = client
            .call_for_result(
                "run",
                json!({ "code": code, "frames": { "every_seconds": 0.3, "separate": true } }),
            )
            .await;
        let sheet_text = sheet["content"][0]["text"].as_str().unwrap_or_default();
        let separate_text = separate_result["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        let image_count = |result: &serde_json::Value| {
            result["content"].as_array().map_or(0, |contents| {
                contents
                    .iter()
                    .filter(|content| content["type"] == "image")
                    .count()
            })
        };

        assert!(
            sheet_text.contains("\n\nPerformance:\nFrames: 4 in ")
                && sheet_text
                    .contains("\n\nFrames: 3 of 4, saved as PNG files, in seconds since the program started: #1 0.0")
                && sheet_text.contains("\nFunctions by self time (")
                && sheet_text.contains(
                    "\nWork per frame (interpreter time without `wait`, input and other awaited calls), 3 frames after \
                     the first: median "
                )
                && sheet_text.contains(
                    "\nGrey Hack estimate per frame, simulated work × the slowdown measured for each workload (not a \
                     game measurement):"
                )
                && sheet_text.contains(" ms, 90th percentile ")
                && sheet_text.contains(" ms (frame #")
                && sheet_text.contains("\n  String building (31–51×): median ")
                && sheet_text.contains("\n  Recursive calls (43–59×): median ")
                && sheet_text.contains("\n  native wait: 4 calls, self "),
            "{sheet_text}"
        );
        assert!(
            separate_text.contains(
                "\n\nFrames: 4 of 4, one image each, in seconds since the program started: #1 0.0"
            ),
            "{separate_text}"
        );
        assert_eq!((image_count(&sheet), image_count(&separate_result)), (0, 4));
        assert_eq!(sheet_text.matches("Saved frame #").count(), 3);

        let files: Vec<_> = std::fs::read_dir(&folder)
            .expect("frame folder")
            .map(|entry| entry.expect("frame file").path())
            .collect();

        assert_eq!(files.len(), 3, "{sheet_text}");
        assert!(files.iter().all(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();

            name.starts_with("frame-") && name.ends_with("s.png")
        }));
        read_complete_png(&files[0]);
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_choose_the_performance_function_limit_and_per_frame_scope() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let mut definitions = String::new();

        for index in 0..20 {
            let _ = write!(
                definitions,
                "f{index} = function\n  return {index}\nend function\nf{index}()\n"
            );
        }

        let code = format!(
            "{definitions}startup = function\n  return 1\nend function\nstartup()\nprint(\"start\", true)\nwait(0.1)\nframeWork = function\n  return 2\nend function\nframeWork()\nprint(\"frame\", true)"
        );
        let (all, _) = client
            .call(
                "run",
                json!({ "code": code.clone(), "performance": true, "function_limit": 0 }),
            )
            .await;
        let (per_frame, _) = client
            .call(
                "run",
                json!({ "code": code, "performance": true, "per_frame": true }),
            )
            .await;

        assert!(all.contains("Functions by self time"), "{all}");
        assert!(!all.contains("15 of"), "{all}");
        assert!(all.contains("f19 at code.src:"), "{all}");
        assert!(per_frame.contains("frameWork at"), "{per_frame}");
        assert!(!per_frame.contains("startup at"), "{per_frame}");
        assert!(!per_frame.contains("f19 at"), "{per_frame}");
    });
}

#[test]
fn should_count_only_calls_after_the_first_frame_per_frame() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "step = function\n  return 1\nend function\nfor i in range(1, 10)\n  step()\nend for\nprint(\"start\", true)\nwait(0.05)\nfor i in range(1, 3)\n  step()\nend for\nprint(\"frame\", true)";

        let (all, _) = client
            .call("run", json!({ "code": code, "performance": true }))
            .await;
        let (per_frame, _) = client
            .call(
                "run",
                json!({ "code": code, "performance": true, "per_frame": true }),
            )
            .await;

        assert!(all.contains("step at code.src:2:3: 13 calls"), "{all}");
        assert!(
            per_frame
                .contains("Calls and times after the first frame; \"per frame\" divides self time"),
            "{per_frame}"
        );
        assert!(
            per_frame.contains("step at code.src:2:3: 3 calls"),
            "{per_frame}"
        );
    });
}

#[test]
fn should_count_key_times_from_the_first_output() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "wait(0.6)\nprint(\"ready\")\nkeys = []\nfor i in range(1, 8)\n  wait(0.26)\n  keys.push(poll_input)\nend for\nprint(\"keys \" + keys.join(\",\"))";
        let keys = json!([{ "key": "w", "at_seconds": 0.4 }]);

        let (from_start, _) = client
            .call("run", json!({ "code": code, "keys": keys.clone() }))
            .await;
        let (from_output, _) = client
            .call(
                "run",
                json!({ "code": code, "keys": keys, "keys_from": "first_output" }),
            )
            .await;

        assert!(from_start.contains("keys w,,,,,,"), "{from_start}");
        assert!(from_output.contains("keys ,w,,,,,"), "{from_output}");
    });
}

#[test]
fn should_count_key_times_from_program_output_after_the_vanilla_init_prompt() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = [
            "#import greybel from \"greybel:util\"",
            "print(\"available \" + greybel.init)",
            "keys = []",
            "for i in range(1, 8)",
            "  wait(0.26)",
            "  keys.push(poll_input)",
            "end for",
            "print(\"keys \" + keys.join(\",\"))",
        ]
        .join("\n");
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "features": [],
                    "keys": [{ "key": "Enter", "at_seconds": 0.0 }, { "key": "w", "at_seconds": 0.4 }],
                    "keys_from": "first_output"
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("available 0"), "{text}");
        assert!(text.contains("keys ,w,,,,,"), "{text}");
        assert!(!text.contains("]gb;"), "{text}");
    });
}

#[test]
fn should_count_key_times_from_the_first_output_with_text() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"loading\")\nwait(0.6)\nprint(\"ready\")\nkeys = []\nfor i in range(1, 8)\n  wait(0.26)\n  keys.push(poll_input)\nend for\nprint(\"keys \" + keys.join(\",\"))";
        let keys = json!([{ "key": "w", "at_seconds": 0.4 }]);

        let (from_first_output, _) = client
            .call(
                "run",
                json!({ "code": code, "keys": keys.clone(), "keys_from": "first_output" }),
            )
            .await;
        let (from_text, _) = client
            .call(
                "run",
                json!({ "code": code, "keys": keys, "keys_from": { "output": "ready" } }),
            )
            .await;

        assert!(
            from_first_output.contains("keys w,,,,,,"),
            "{from_first_output}"
        );
        assert!(from_text.contains("keys ,w,,,,,"), "{from_text}");
    });
}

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

#[test]
fn should_count_key_times_from_the_first_scene_frame() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": SCENE_KEY_CODE,
                    "keys": [{ "key": "w", "at_seconds": 0.5, "duration_seconds": 1 }],
                    "keys_from": "first_output",
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(!text.contains("frames with keys: 0"), "{text}");
        assert!(
            text.contains(
                "Keys read by the program, in seconds since the program started (`keys` count from the first \
                 output, which came at "
            ),
            "{text}"
        );
    });
}

#[test]
fn should_report_keys_that_never_start() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code =
            "keys = []\nfor i in range(1, 4)\n  wait(0.26)\n  keys.push(poll_input)\nend for";
        let keys = json!([{ "key": "w", "at_seconds": 0 }]);
        let (from_output, _) = client
            .call(
                "run",
                json!({ "code": code, "keys": keys.clone(), "keys_from": "first_output" }),
            )
            .await;
        let (from_text, _) = client
            .call(
                "run",
                json!({
                    "code": format!("print(\"loading\")\n{code}"),
                    "keys": keys.clone(),
                    "keys_from": { "output": "ready" },
                }),
            )
            .await;
        let result = client
            .call_for_result(
                "run_tests",
                json!({
                    "code": code,
                    "cases": [{ "keys": keys, "keys_from": "first_output", "expected_output": "" }],
                }),
            )
            .await;
        let cases = result["content"][0]["text"].as_str().unwrap_or_default();

        assert!(
            from_output.contains(
                "No key was sent: the program never produced a first frame (keys_from: first_output)."
            ),
            "{from_output}"
        );
        assert!(
            from_text.contains(
                "No key was sent: the terminal never showed \"ready\" (keys_from: output)."
            ),
            "{from_text}"
        );
        assert!(cases.starts_with("0 of 1 cases passed."), "{cases}");
        assert!(
            cases.contains("No key was sent: the program never produced a first frame"),
            "{cases}"
        );
    });
}

#[test]
fn should_list_the_keys_read_by_a_failing_case() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let result = client
            .call_for_result(
                "run_tests",
                json!({
                    "code": "user_input(\"Press any key\", false, true)\nprint(\"moved 0\")",
                    "cases": [
                        {
                            "name": "fails",
                            "input": [""],
                            "keys": [{ "key": "w", "at_seconds": 0.1 }],
                            "numbers": [{ "after": "moved ", "min": 60 }]
                        },
                        { "name": "passes", "keys": [{ "key": "w", "at_seconds": 0.1 }] }
                    ],
                }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert!(text.starts_with("1 of 2 cases passed."), "{text}");
        assert!(
            text.contains("\n  Keys read by the program, in seconds since the program started:\n    \"w\" at 0.1"),
            "{text}"
        );
        assert!(text.contains(", any-key input"), "{text}");
        assert_eq!(
            text.matches("Keys read by the program").count(),
            1,
            "{text}"
        );
    });
}

#[test]
fn should_require_a_file_for_frame_output_without_inline_images() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "frames": { "count": 2 }, "images": "saved" }),
            )
            .await;

        assert!(is_error, "{text}");
        assert!(
            text.starts_with("`images: \"saved\"` returns no frame images, so `frames` needs `folder` or `sheet_path`"),
            "{text}"
        );
    });
}

#[test]
fn should_list_the_work_of_each_frame_and_repeat_runs() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "for frame in range(1, 5)\n  total = 0\n  for i in range(1, frame * 2000)\n    total = total + i\n  end for\n  print(frame, true)\n  wait(0.05)\nend for";

        let (work, _) = client
            .call(
                "run",
                json!({ "code": code, "performance": true, "frame_work": true, "repeat": 3 }),
            )
            .await;
        let (repeat_error, _) = client
            .call("run", json!({ "code": code, "repeat": 3 }))
            .await;

        assert!(
            work.contains(
                "\nWork of each frame in ms, by frame number; the chart scales to the maximum of "
            ),
            "{work}"
        );
        assert!(work.contains("\n  #1–#5: "), "{work}");
        assert!(
            work.contains("\nWork per frame over 3 runs (3 with frames after the first), as the median across runs"),
            "{work}"
        );
        assert!(work.contains("\n  90th percentile: "), "{work}");
        assert!(
            repeat_error.contains("`repeat` takes 2 to 10 runs"),
            "{repeat_error}"
        );
    });
}

#[test]
fn should_list_source_lines_by_self_time() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-line-profile-{}", std::process::id()));
    let file = folder.join("lines.src");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(
        &file,
        "total = 0\nfor i in range(1, 2000)\n  total = total + str(i).len\nend for\nwait(0.2)\nprint(total)",
    )
    .expect("writes the program");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = file.display().to_string();
        let (lines, _) = client
            .call(
                "run",
                json!({ "path": path, "performance": true, "line_profile": true, "line_limit": 2 }),
            )
            .await;
        let (without, _) = client
            .call("run", json!({ "path": path, "performance": true }))
            .await;

        assert!(lines.contains("\nLines by self time ("), "{lines}");
        assert!(lines.contains(", 2 of 5:"), "{lines}");
        assert!(
            lines.contains(":3: 2000 hits, self ")
                && lines.contains("%: total = total + str(i).len"),
            "{lines}"
        );
        assert!(!lines.contains(":5: "), "{lines}");
        assert!(!without.contains("Lines by self time"), "{without}");
    });
    std::fs::remove_dir_all(&folder).expect("removes the folder");
}

#[test]
fn should_capture_frames_at_explicit_times() {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-timed-frames-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "print(\"zero\", true)\nwait(0.4)\nprint(\"one\", true)\nwait(0.4)\nprint(\"two\", true)";

        let result = client
            .call_for_result(
                "run",
                json!({ "code": code, "frames": {
                    "at_seconds": [0.2, 0.6, 0.7],
                    "separate": true,
                    "folder": folder.display().to_string(),
                    "sheet_path": folder.join("sheet").join("all.png").display().to_string()
                } }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        let image_count = result["content"].as_array().map_or(0, |contents| {
            contents
                .iter()
                .filter(|content| content["type"] == "image")
                .count()
        });

        assert!(
            text.contains(
                "\n\nFrames: 2 of 3, one image each, in seconds since the program started:"
            ),
            "{text}"
        );
        assert_eq!(image_count, 2, "{text}");
        assert!(
            text.contains("0.60 s, 0.70 s show the same frame #2."),
            "{text}"
        );
        assert!(text.contains("Saved the contact sheet to "), "{text}");
        assert!(folder.join("sheet").join("all.png").is_file());
        assert_eq!(
            std::fs::read_dir(&folder)
                .expect("timed frame folder")
                .count(),
            3
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_count_frame_times_from_the_first_statement_after_compiling() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let suffix = (0..60_000).fold(String::new(), |mut code, index| {
            let _ = writeln!(code, "suffix{index} = {index}");

            code
        });
        let code =
            format!("print(\"first\", true)\nwait(0.4)\nprint(\"second\", true)\nexit\n{suffix}");
        let result = client
            .call_for_result(
                "run",
                json!({ "code": code, "frames": { "at_seconds": [0.2], "separate": true } }),
            )
            .await;
        let text = result["content"][0]["text"].as_str().unwrap_or_default();

        assert!(
            text.contains(
                "\n\nFrames: 1 of 2, one image each, in seconds since the program started: #1 0.0"
            ),
            "{text}"
        );
        assert!(!text.contains("before the first frame"), "{text}");
    });
}

#[test]
fn should_warn_about_multi_print_replacement_frames() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(\"one\", true)\nprint(\"two\")\nprint(\"three\")\nwait(0.3)\nprint(\"next\")", "performance": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("Frame drawing: 3 prints after a replace per frame."),
            "{text}"
        );
        assert!(text.contains("may show the frame half drawn"), "{text}");
    });
}

#[test]
fn should_not_warn_about_diagnostics_after_the_final_frame() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(\"frame\", true)\nprint(\"diagnostic\")", "performance": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(!text.contains("Frame drawing:"), "{text}");
    });
}

#[test]
fn should_omit_terminal_text_and_retain_other_results() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(\"large secret\")", "terminal": "none", "report": "summary", "performance": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(!text.contains("Terminal:"), "{text}");
        assert!(!text.contains("large secret"), "{text}");
        assert!(text.contains("\n\nSummary:\n"), "{text}");
        assert!(text.contains("\n\nPerformance:\n"), "{text}");
    });
}

#[test]
fn should_run_each_case_with_its_own_path() {
    let folder = crate::support::code::create_project_from_files(
        "case-paths",
        &[
            ("greybel.json", "{}"),
            ("logic.src", "print(\"logic ok\")"),
            ("game.src", "print(\"game ok\")"),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "cases": [
                        { "name": "logic", "path": folder.join("logic.src").display().to_string(), "contains": ["logic ok"] },
                        { "name": "game", "path": folder.join("game.src").display().to_string(), "contains": ["game ok"] }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("2 of 2"), "{text}");
    });
}

#[test]
fn should_list_when_the_program_read_each_key() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "t = time\nwhile time - t < 1.6\n  k = poll_input\n  wait(0.05)\nend while",
                    "keys": [
                        { "key": "w", "at_seconds": 0.2, "duration_seconds": 0.8 },
                        { "key": "Space", "at_seconds": 1.2, "duration_seconds": 0.1 }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains(
                "Keys read by the program, in seconds since the program started:\n  \"w\" at 0."
            ),
            "{text}"
        );
        assert!(text.contains(", polls "), "{text}");
        assert!(text.contains("\n  \" \" (Space) at 1."), "{text}");
    });
}

#[test]
fn should_list_key_times_on_the_clock_of_the_frames() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let code = "start = time\nwait(1)\nprint(\"ready at \" + round(time - start, 3))\nread = -1\nn = 0\nwhile n \
                    < 60\n  n = n + 1\n  k = poll_input\n  if k != \"\" and read < 0 then read = time - start\n  \
                    print(\"iteration \" + n, true)\n  wait(0.02)\nend while\nprint(\"read at \" + round(read, 3))";
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "keys": [{ "key": "d", "at_seconds": 0.5 }],
                    "keys_from": { "output": "ready at" },
                    "frames": { "every_seconds": 0.05, "from_seconds": 1.3, "to_seconds": 1.9, "changes": true },
                    "images": "saved",
                }),
            )
            .await;
        let clock_start: f64 = text
            .split("(`keys` count from the output \"ready at\", which came at ")
            .nth(1)
            .and_then(|tail| tail.split(" s)").next())
            .and_then(|seconds| seconds.parse().ok())
            .expect("the key list states when the output came");
        let key_line = read_key_lines(&text)
            .into_iter()
            .next()
            .expect("a key line");
        let key_time: f64 = key_line
            .split(" at ")
            .nth(1)
            .and_then(|tail| tail.split(" s").next())
            .and_then(|seconds| seconds.parse().ok())
            .expect("a key time");
        let key_frame: usize = key_line
            .split("(frame ")
            .nth(1)
            .and_then(|tail| tail.split(')').next())
            .and_then(|frame| frame.parse().ok())
            .expect("a key frame");
        let read_time: f64 = text
            .split("read at ")
            .nth(1)
            .and_then(|tail| tail.lines().next())
            .and_then(|seconds| seconds.parse().ok())
            .expect("the program's read time");
        let labels: Vec<(usize, f64)> = text
            .split("in seconds since the program started: ")
            .nth(1)
            .and_then(|tail| tail.lines().next())
            .expect("a frame list")
            .split_whitespace()
            .collect::<Vec<_>>()
            .chunks(2)
            .filter_map(|pair| {
                let number = pair.first()?.strip_prefix('#')?.parse().ok()?;
                let seconds = pair.get(1)?.strip_suffix('s')?.parse().ok()?;

                Some((number, seconds))
            })
            .collect();

        assert!(!is_error, "{text}");
        assert!((0.95..2.0).contains(&clock_start), "{text}");
        assert!((key_time - read_time).abs() < 0.1, "{text}");
        assert!((0.49..0.9).contains(&(key_time - clock_start)), "{text}");
        assert!(
            labels
                .iter()
                .filter(|(number, _)| *number <= key_frame)
                .all(|(_, seconds)| *seconds <= key_time + 0.01),
            "{text}"
        );
        assert!(
            labels
                .iter()
                .filter(|(number, _)| *number > key_frame)
                .all(|(_, seconds)| *seconds >= key_time - 0.01),
            "{text}"
        );
        assert!(
            labels.iter().any(|(number, _)| *number <= key_frame)
                && labels.iter().any(|(number, _)| *number > key_frame),
            "{text}"
        );
    });
}

#[test]
fn should_count_until_seconds_from_keys_from() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let description = client
            .list_tools()
            .await
            .into_iter()
            .find(|tool| tool["name"] == "run")
            .expect("the run tool")["inputSchema"]["$defs"]["KeyInput"]["properties"]["until_seconds"]
            ["description"]
            .as_str()
            .expect("a description")
            .to_owned();
        let code = "start = time\nwait(1)\nprint(\"ready\")\nwhile time - start < 3\n  k = poll_input\n  if k != \"\" \
                    then print(\"read \" + k + \" at \" + round(time - start, 2))\n  wait(0.05)\nend while";
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": code,
                    "keys": [{ "key": "d", "at_seconds": 0.2, "repeat_seconds": 0.5, "until_seconds": 1.3 }],
                    "keys_from": { "output": "ready" },
                }),
            )
            .await;
        let key_times: Vec<f64> = read_key_lines(&text)
            .iter()
            .filter_map(|line| line.split(" at ").nth(1)?.split(" s").next()?.parse().ok())
            .collect();
        let read_count = text.matches("\nread d at ").count();
        let clock_start = read_key_clock_start(&text);

        assert!(description.contains("after `keys_from`"), "{description}");
        assert!(!is_error, "{text}");
        assert_eq!(read_count, 3, "{text}");
        assert_eq!(key_times.len(), 3, "{text}");
        assert!(
            key_times
                .iter()
                .zip([0.2, 0.7, 1.2])
                .all(|(time, offset)| (-0.02..0.3).contains(&(time - clock_start - offset))),
            "{text}"
        );
    });
}

#[test]
fn should_list_each_press_of_a_key_read_in_consecutive_polls() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let keys = json!([
            { "key": "UpArrow", "at_seconds": 1.0, "duration_seconds": 0.6 },
            { "key": "DownArrow", "at_seconds": 2.4 },
            { "key": "DownArrow", "at_seconds": 2.7 }
        ]);

        for params in [json!([]), json!(["--vanilla"])] {
            let (text, is_error) = client
                .call(
                    "run",
                    json!({
                        "code": KEY_LOG_CODE,
                        "params": params,
                        "keys": keys,
                        "keys_from": { "output": "ready" },
                    }),
                )
                .await;
            let entries: Vec<&str> = text
                .lines()
                .skip_while(|line| !line.starts_with("Keys read by the program"))
                .skip(1)
                .take_while(|line| line.starts_with("  "))
                .map(str::trim)
                .collect();
            let polls: Vec<u32> = entries
                .iter()
                .filter_map(|line| line.split(", poll ").nth(1))
                .filter_map(|poll| poll.parse().ok())
                .collect();

            assert!(!is_error, "{text}");
            assert_eq!(
                read_listed_keys(&text),
                ["\"UpArrow\"", "\"DownArrow\"", "\"DownArrow\""],
                "{text}"
            );
            assert!(entries[0].contains(", polls "), "{text}");
            assert_eq!(polls.len(), 2, "{text}");
            assert_eq!(polls[0] + 1, polls[1], "{text}");
        }
    });
}

#[test]
fn should_read_an_active_key_through_a_tap_as_grey_hack_does_with_and_without_key_capture() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (vanilla, _) = client
            .call(
                "run",
                json!({
                    "code": KEY_LOG_CODE,
                    "params": ["--vanilla"],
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
fn should_list_the_keys_sent_to_a_vanilla_terminal_one_at_a_time() {
    run(async {
        let hook = start_game_hook_with_paced_updates(Duration::from_millis(50), |_| {
            (0..30)
                .map(|_| {
                    let reply: Reply = Box::new(|_| {});

                    reply
                })
                .collect()
        });
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "keys": [
                        { "key": "a", "at_seconds": 0.1, "duration_seconds": 1.0 },
                        { "key": "b", "at_seconds": 0.4, "duration_seconds": 0.2 }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(read_listed_keys(&text), ["\"a\"", "\"b\""], "{text}");
        assert!(
            text.contains(
                "\nWithout key capture (`greybel.init`), `poll_input` gets the keys of `keys` one at a time: a key \
                 that goes down releases the key that is down, which isn't pressed again.\n  \"a\" went up at 0.40 s \
                 when \"b\" went down"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_send_every_key_down_to_a_terminal_that_captures_keys() {
    run(async {
        let key_log = Arc::new(std::sync::Mutex::new(Vec::new()));
        let hook = start_game_hook_with_key_log(
            Duration::from_millis(50),
            |_| {
                (0..40)
                    .map(|_| {
                        let reply: Reply = Box::new(|_| {});

                        reply
                    })
                    .collect()
            },
            Some(Arc::clone(&key_log)),
        );
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "keys": [
                        { "key": "a", "at_seconds": 0.6, "duration_seconds": 0.8 },
                        { "key": "b", "at_seconds": 0.9, "duration_seconds": 0.2 }
                    ],
                }),
            )
            .await;
        let mut key_log = key_log.lock().expect("the key log").clone();

        // The key repeats every 250 ms without a new press; only changes count.
        key_log.dedup_by(|entry, previous| {
            !entry.starts_with('+')
                && *entry
                    == previous
                        .rsplit_once(' ')
                        .map_or(previous.as_str(), |(_, active)| active)
        });

        assert!(!is_error, "{text}");
        assert_eq!(key_log, ["+a a", "+b a,b", "a", ""], "{key_log:?}\n{text}");
        assert_eq!(read_listed_keys(&text), ["\"a\"", "\"b\""], "{text}");
        assert!(text.contains("\n  \"a\" from 0.6"), "{text}");
        assert!(
            text.contains(" s to 1.3") || text.contains(" s to 1.40"),
            "{text}"
        );
        assert!(!text.contains("one at a time"), "{text}");
    });
}

#[test]
fn should_list_each_press_of_a_key_sent_again_as_it_goes_up() {
    run(async {
        let hook = start_game_hook_with_key_log(
            Duration::from_millis(50),
            |_| {
                (0..40)
                    .map(|_| {
                        let reply: Reply = Box::new(|_| {});

                        reply
                    })
                    .collect()
            },
            None,
        );
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "print(1)",
                    "in_game": true,
                    "keys": [
                        { "key": "a", "at_seconds": 0.6, "duration_seconds": 0.3 },
                        { "key": "a", "at_seconds": 0.9, "duration_seconds": 0.3 }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert_eq!(read_listed_keys(&text), ["\"a\"", "\"a\""], "{text}");
        assert!(text.contains("\n  \"a\" from 0.6"), "{text}");
        assert!(text.contains("\n  \"a\" from 0.9"), "{text}");
    });
}

#[test]
fn should_list_keys_by_the_text_the_program_reads() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": "seen = []\nt = time\nwhile time - t < 1.6\n  k = poll_input\n  if k != \"\" then seen.push(k)\n  wait(0.05)\nend while\nprint(\"read \" + seen.join(\",\"))\nprint(\"pressed [\" + user_input(\"\", false, true) + \"]\")",
                    "keys": [
                        { "key": "LeftArrow", "at_seconds": 0.1, "duration_seconds": 0.1 },
                        { "key": "Enter", "at_seconds": 0.5 },
                        { "key": "F5", "at_seconds": 0.9 },
                        { "key": "Tab", "at_seconds": 1.3 },
                        { "key": "Enter", "at_seconds": 1.8 }
                    ],
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("read LeftArrow,Enter,F5,Tab\n"), "{text}");
        assert!(text.contains("pressed []"), "{text}");

        let listing: Vec<&str> = text
            .lines()
            .skip_while(|line| !line.starts_with("Keys read by the program"))
            .skip(1)
            .take_while(|line| line.starts_with("  "))
            .map(|line| line.trim().split(" at ").next().unwrap_or_default())
            .collect();

        assert_eq!(
            listing,
            [
                "\"LeftArrow\"",
                "\"Enter\"",
                "\"F5\"",
                "\"Tab\"",
                "\"\" (Enter)"
            ],
            "{text}"
        );
    });
}

#[test]
fn should_name_the_current_folder_entry_a_request_without_a_program_runs() {
    let folder = create_project_from_files(
        "implicit-entry",
        &[
            ("greybel.json", r#"{"entries": ["src/main.src"]}"#),
            ("src/main.src", "print(\"main ran\")"),
        ],
    );
    let (tests, single, explicit) = run_in_current_directory(&folder, async {
        let mut client = Client::connect(create_options()).await;
        let (tests, _) = client
            .call(
                "run_tests",
                json!({ "cases": [{ "name": "main", "contains": ["main ran"] }] }),
            )
            .await;
        let (single, _) = client.call("run", json!({})).await;
        let (explicit, _) = client.call("run", json!({ "path": "src/main.src" })).await;

        (tests, single, explicit)
    });
    let note = "No `code`, `path` or `project` was given, so the program is `src/main.src`, an entry of the \
                `greybel.json` in the current folder.";

    assert!(
        tests.starts_with(&format!("1 of 1 cases passed.\n{note}\n\nPASS 1 \"main\"")),
        "{tests}"
    );
    assert!(single.contains(note), "{single}");
    assert!(!explicit.contains("No `code`"), "{explicit}");
}

#[test]
fn should_list_changes_between_frame_selection() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, _) = client
            .call(
                "run",
                json!({
                    "code": "print(\"one\")\nwait(0.1)\nprint(\"one\", true)\nwait(0.1)\nprint(\"two\", true)",
                    "frames": { "count": 3, "changes": true },
                    "images": "saved",
                    "terminal": "none"
                }),
            )
            .await;

        assert!(
            text.contains("Frames: 3 of 3, without images, in seconds since the program started:"),
            "{text}"
        );
        assert!(text.contains(" → #2 0.1"), "{text}");
        assert!(text.contains(": 0 pixels changed (0.00%)\n"), "{text}");
        assert!(text.contains(" → #3 0.2"), "{text}");
        assert!(text.contains("pixel rows"), "{text}");
        assert!(!text.contains("flicker"), "{text}");
    });
}

#[test]
fn should_list_the_changes_of_a_scene_animation_without_flicker() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": SPRITE_MOTION_CODE,
                    "frames": { "every_seconds": 0.25, "changes": true },
                    "images": "saved",
                    "terminal": "none"
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains(" pixels changed ("), "{text}");
        assert!(!text.contains("flicker"), "{text}");
    });
}

#[test]
fn should_run_test_cases_in_the_game() {
    run(async {
        let hook = MockMessageHook::start(
            Arc::new(|request| match request {
                MessageHookNotification::HealthCheckRpc(_) => {
                    vec![MockMessageHook::create_reply(StatusRpc {
                        status: true,
                        has_player_client: true,
                        is_single_player: true,
                        plugin_version: PLUGIN_VERSION.into(),
                        game_version: "0.9".into(),
                    })]
                }
                MessageHookNotification::TerminalImageCapabilityRpc(_) => {
                    vec![MockMessageHook::create_reply(TerminalImageSupportRpc {
                        version: 1,
                        graphics_available: false,
                    })]
                }
                MessageHookNotification::CreateContextRpc(request) => {
                    let context_id = request.context_id.to_string();

                    vec![
                        MockMessageHook::create_reply(ContextCreationRpc {
                            context_id: context_id.clone().into(),
                            terminal_pid: 42,
                            streaming_modes: None,
                        }),
                        MockMessageHook::create_reply(PrintSentClientRpc {
                            zip_output: Bytes::from_text("from the game"),
                            replace_text: false,
                            window_pid: 42,
                        }),
                        MockMessageHook::create_reply(ContextCompletionRpc {
                            context_id: context_id.into(),
                            is_failed: false,
                            covered_microseconds: None,
                        }),
                    ]
                }
                _ => Vec::new(),
            }),
            None,
        );
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run_tests",
                json!({
                    "code": "print(\"simulator\")",
                    "in_game": true,
                    "cases": [
                        { "name": "game", "contains": ["from the game"], "keys_from": "first_output" },
                        { "name": "simulator", "contains": ["simulator"] }
                    ]
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("1 of 2 cases passed"), "{text}");
        assert!(text.contains("simulator"), "{text}");
    });
}

/// Grey Hack's message hook runs an in-game run's commands and shows their failures only in the game, so the MCP's
/// model of the terminal keeps its own failures out of the terminal text.
#[test]
fn should_show_only_the_printed_text_of_an_in_game_run_with_an_image_offset() {
    let image = |image, width| Command::Image {
        image,
        width,
        height: 1,
        has_pivot: false,
        pivot: Point { x: 0.0, y: 0.0 },
        pixels: vec![0; width as usize],
    };
    let lines = [
        CommandBatch::write_commands(&[
            Command::Palette {
                first: 0,
                colors: vec![0xff00_00ff],
            },
            Command::ImageOffset { first: 1 },
        ]),
        CommandBatch::write_commands(&[image(0, 1), image(1, 2)]),
        CommandBatch::write_commands(&[
            Command::Scene {
                kind: SceneKind::Flat,
                area: SceneRectangle {
                    x: 0.0,
                    y: 0.0,
                    width: 4,
                    height: 4,
                },
                scale: 1.0,
                background: 0xff,
            },
            Command::Sprite {
                object: 1,
                image: 2,
                source: Area {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                has_pivot: false,
                pivot: Point { x: 0.0, y: 0.0 },
                placement: Placement {
                    x: 0.0,
                    y: 0.0,
                    rotation: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                },
                order: 0,
            },
            Command::Show,
        ]),
        CommandBatch::write_commands(&[Command::DestroyImage { image: 9 }]),
        "done".to_owned(),
    ]
    .join("\n");

    run(async move {
        let hook = start_game_hook_with_output(lines);
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let (text, is_error) = client
            .call(
                "run",
                json!({ "code": "print(1)", "in_game": true, "commands": true }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.contains("\nTerminal:\ndone\n\n\nTerminal-extension commands: "),
            "{text}"
        );
        assert!(
            text.contains(
                "\n- image_offset first: 1\n- image image=1 width=1 height=1 pixels=[0]\n- image image=2 width=2 \
                 height=1 pixels=[0, 0]\n"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "\nCommands that failed in the MCP's model of the game's terminal, not in Grey Hack \
                 (`term.state.failure_count` counts Grey Hack's): 1, first: terminal extension: command 0 \
                 (destroy_image): there is no image 9"
            ),
            "{text}"
        );
    });
}

#[test]
fn should_list_transactions_with_the_lines_as_printed() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let first =
            CommandBatch::write_commands(&[Command::Begin { transaction: 1 }, Command::Show]);
        let second = CommandBatch::write_commands(&[Command::Commit {
            transaction: 1,
            command_count: 5,
        }]);
        let code = [&first, &second]
            .iter()
            .map(|line| {
                format!(
                    "print(char(27) + \"{}\" + char(7))",
                    &line[1..line.len() - 1]
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        let (text, _) = client
            .call("run", json!({ "code": code, "commands": true }))
            .await;

        assert!(
            text.contains(&format!(
                "Terminal-extension commands: 2 lines of {} characters; begin 1, commit 1, show 1.",
                first.encode_utf16().count() + second.encode_utf16().count()
            )),
            "{text}"
        );
        assert!(
            text.contains("\nTransactions:\n- transaction 1: incomplete, 1 commands received"),
            "{text}"
        );
    });
}

/// The terminal extension moves a transaction's commands to its commit; each frame counts the text the program printed.
#[test]
fn should_count_the_printed_text_of_transaction_frames() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let first = CommandBatch::write_commands(&[
            Command::Begin { transaction: 1 },
            Command::Palette {
                first: 0,
                colors: vec![0xff00_00ff; 200],
            },
        ]);
        let second = CommandBatch::write_commands(&[Command::Commit {
            transaction: 1,
            command_count: 1,
        }]);
        let code = [&first, &second]
            .iter()
            .map(|line| {
                format!(
                    "print(char(27) + \"{}\" + char(7))\nwait(0.3)",
                    &line[1..line.len() - 1]
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        let (text, is_error) = client
            .call("run", json!({ "code": code, "performance": true }))
            .await;
        let first_units = first.encode_utf16().count();

        assert!(!is_error, "{text}");
        assert!(text.contains("\nFrames: 2 in "), "{text}");
        assert!(
            text.contains(&format!(
                "\nOutput per frame: median {first_units} characters, max {first_units}; "
            )),
            "{text}"
        );
    });
}

#[test]
fn should_record_keys_pressed_during_a_transaction() {
    run(async move {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "run",
                json!({
                    "code": create_transaction_key_code(),
                    "keys": [{ "key": "RightArrow", "at_seconds": 0.05 }, { "key": "b", "at_seconds": 1.5 }],
                    "keys_from": { "output": "ready" }
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.contains("applied 1\npolled RightArrow,b\n"), "{text}");
    });
}

#[test]
fn should_note_that_the_images_of_a_failed_run_show_the_failure() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-failure-{}", std::process::id()));
    let reference = folder.join("reference.png");

    std::fs::create_dir_all(&folder).expect("creates the folder");
    run(async {
        let mut client = Client::connect(create_options()).await;

        client
            .call(
                "run",
                json!({ "code": "print(1)", "screenshot_path": reference, "images": "saved" }),
            )
            .await;

        let (text, _) = client
            .call(
                "run",
                json!({
                    "code": "m = {}\nprint(m[\"a\"])",
                    "compare_image": reference,
                    "compare_path": folder.join("comparison.png"),
                    "images": "saved"
                }),
            )
            .await;

        assert!(
            text.starts_with(
                "The program failed: Key Not Found: 'a' not found in map\n  at code.src:2:9\nThe screenshot and \
                 the comparison image show the terminal when the program failed.\n"
            ),
            "{text}"
        );
        assert_eq!(text.matches("The program failed").count(), 1, "{text}");
    });
    std::fs::remove_dir_all(&folder).expect("removes the folder");
}

#[test]
fn should_note_scene_frames_shown_faster_than_the_terminal_updates() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let create_code = |pause: &str| {
            format!(
                "#import scene from \"greybel:scene\"\n#import greybel from \"greybel:util\"\ngreybel.init\nview = scene.Scene.create(0, 0, 8, 8, 2)\nbox = view.add_rectangle(0, 0, 4, 4, \"ffffff\")\nstart = time\nn = 0\nwhile time - start < 1\n  box.move(n % 4, 0)\n  view.show\n  n += 1\n{pause}end while"
            )
        };
        let (fast, _) = client
            .call(
                "run",
                json!({ "code": create_code(""), "performance": true, "terminal": "none" }),
            )
            .await;
        let (paced, _) = client
            .call(
                "run",
                json!({ "code": create_code("  wait(0.1)\n"), "performance": true, "terminal": "none" }),
            )
            .await;

        assert!(
            fast.contains("scene frames (`Show` commands) in ")
                && fast.contains("so most frames are never seen; wait for the next tic"),
            "{fast}"
        );
        assert!(!paced.contains("never seen"), "{paced}");
    });
}

#[test]
fn should_estimate_a_scene_program_with_the_slowdown_of_scene_programs() {
    run(async {
        let code = "#import greybel from \"greybel:util\"\n#import scene from \"greybel:scene\"\ngreybel.init\nview = scene.Scene.create(0, 0, 8, 8)\nfor i in range(1, 5)\n  view.show\n  print(i, true)\n  wait(0.05)\nend for";
        let arguments = json!({ "code": code, "performance": true });
        let mut client = Client::connect(create_options()).await;
        let full = client.call("run", arguments.clone()).await.0;
        let hook = start_single_player_hook();
        let mut game_client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let brief = game_client.call("run", arguments).await.0;

        let spread = "a rough range: the simulator's own time varies about 2× with the processor core it runs on \
                      (16–25× was measured on an M5 Max's faster cores, 8–10× on its slower ones), and a busy \
                      machine slows Grey Hack more than the simulator";

        assert!(
            full.contains(
                "\nGrey Hack estimate per frame, simulated work × the slowdown measured on programs that draw with \
                 greybel:scene (8–25×; not a game measurement): median "
            ) && full.contains(&format!(
                "\n  This is {spread}. Measure it in the game with `in_game: true` and `performance`."
            )) && !full.contains("String building"),
            "{full}"
        );
        assert!(
            brief.contains("\nGrey Hack estimate per frame: median ")
                && brief.contains(&format!(
                    " × 8–25 measured on programs that draw with greybel:scene, {spread}"
                ))
                && brief.contains("; the game is available, so `in_game: true` measures it."),
            "{brief}"
        );
    });
}

#[test]
fn should_estimate_a_rich_text_frame_program_with_the_slowdown_of_text_frames() {
    run(async {
        let code = "line = \"<color=#ff0000>\" + \"x\" * 100 + \"</color>\"\nfor i in range(1, 5)\n  print(([line] * \
                    30).join(char(10)), true)\n  wait(0.05)\nend for";
        let arguments = json!({ "code": code, "performance": true, "terminal": "none" });
        let mut client = Client::connect(create_options()).await;
        let full = client.call("run", arguments.clone()).await.0;
        let small = client
            .call(
                "run",
                json!({ "code": "for i in range(1, 5)\n  print(i, true)\n  wait(0.05)\nend for", "performance": true }),
            )
            .await
            .0;
        let hook = start_single_player_hook();
        let mut game_client = Client::connect(ServerOptions {
            allow_game: true,
            port: hook.port,
            ..create_options()
        })
        .await;
        let brief = game_client.call("run", arguments).await.0;

        assert!(
            full.contains(
                "\nGrey Hack estimate per frame, simulated work × the slowdown measured on programs that draw \
                 rich-text frames (8–37×; not a game measurement), applied because the frames print a median 3719 \
                 characters without greybel:scene: median "
            ) && full.contains("a text interface frame 16–18×")
                && full.contains("a platformer drawing 80 × 54 half-block cells 8–19×")
                && full.contains("\n  This is a rough range: the factor depends on what a frame does")
                && full.contains("Measure it in the game with `in_game: true` and `performance`.")
                && !full.contains("String building"),
            "{full}"
        );
        assert!(small.contains("String building"), "{small}");
        assert!(
            brief.contains(
                "(simulated work × 8–37 measured on programs that draw rich-text frames, as this one's frames print \
                 a median 3719 characters without greybel:scene, a rough range: the factor depends on what a frame \
                 does, as built-in calls such as `replace`, `join` and slicing cost relatively less in Grey Hack, and \
                 the simulator's own time varies about 2× with the processor core it runs on (complete games measured \
                 8–19×, single frame workloads 16–37×)"
            ),
            "{brief}"
        );
    });
}

#[test]
fn should_shorten_grey_hack_estimates_when_the_game_is_available() {
    run(async {
        let code = "for i in range(1, 5)\n  print(i, true)\n  wait(0.05)\nend for";
        let mut texts = Vec::new();

        // The mock hook takes one connection, and each estimate checks the game once.
        for (tool, arguments) in [
            ("run", json!({ "code": code, "performance": true })),
            (
                "benchmark",
                json!({ "body": "x = i * 2", "iterations": 1000 }),
            ),
        ] {
            let hook = start_single_player_hook();
            let mut client = Client::connect(ServerOptions {
                allow_game: true,
                port: hook.port,
                ..create_options()
            })
            .await;

            texts.push(client.call(tool, arguments).await.0);
        }

        let [run_text, benchmark_text] = <[String; 2]>::try_from(texts).expect("two results");

        assert!(
            run_text.contains("\nGrey Hack estimate per frame: median ")
                && run_text.contains("; the game is available, so `in_game: true` measures it."),
            "{run_text}"
        );
        assert!(!run_text.contains("String building"), "{run_text}");
        assert!(!run_text.contains("Profiling makes this run"), "{run_text}");
        assert!(
            benchmark_text.contains("\nGrey Hack estimate per iteration: ")
                && benchmark_text
                    .ends_with("the game is available, so `in_game: true` measures it."),
            "{benchmark_text}"
        );
        assert!(!benchmark_text.contains("Numeric loop"), "{benchmark_text}");
    });
}

fn create_stale_frame_updates(context_id: &str, has_end_image: bool) -> Vec<Reply> {
    let mut updates: Vec<Reply> = (1..=31)
        .map(|update| {
            let color = if update == 31 { "blue" } else { "red" };
            let print = MockMessageHook::create_reply(PrintSentClientRpc {
                zip_output: Bytes::from_text(&format!("{color} {update}")),
                replace_text: true,
                window_pid: 42,
            });
            let game_frame = MockMessageHook::create_reply(create_game_frame(
                context_id,
                update * 30_000,
                [17, 29].contains(&update).then(|| create_png([255, 0, 0])),
            ));
            let reply: Reply = Box::new(move |channel| {
                print(channel);
                game_frame(channel);
            });

            reply
        })
        .collect();

    if has_end_image {
        updates.push(MockMessageHook::create_reply(TerminalImageRpc {
            context_id: context_id.to_owned().into(),
            time_microseconds: 1_000_000,
            png: Bytes(create_png([0, 0, 255])),
            error_message: "".into(),
        }));
    }

    updates
}

async fn run_stale_frame_program(port: u16) -> String {
    let mut client = Client::connect(ServerOptions {
        allow_game: true,
        port,
        ..create_options()
    })
    .await;
    let (text, is_error) = client
        .call(
            "run",
            json!({
                "code": "print(1)",
                "in_game": true,
                "frames": { "at_seconds": [0.6, 1.6, 2.3, 2.8] },
            }),
        )
        .await;

    assert!(!is_error, "{text}");

    text
}

fn create_game_frame(
    context_id: &str,
    time_microseconds: i64,
    png: Option<Vec<u8>>,
) -> TerminalFrameRpc<'static> {
    TerminalFrameRpc {
        context_id: context_id.to_owned().into(),
        time_microseconds,
        layout_microseconds: None,
        character_count: None,
        extension_microseconds: None,
        command_character_count: None,
        show_count: None,
        capture_microseconds: png.as_ref().map(|_| 10_000),
        png: png.map(Bytes),
    }
}
