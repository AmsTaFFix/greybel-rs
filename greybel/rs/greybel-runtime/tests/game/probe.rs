use greybel_io::Key;
use greyhack_terminal_text::RgbaImage;

use super::parity::{decode_png, measure_rows, pixel};
use crate::support::editor::{CaptureGameTerminal, Exit, Feature, GameCapture};
use crate::support::game::{run_game_image_test, run_game_program_feature_test};
use crate::support::{Harness, MAIN};

const SCENE_SOURCE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
r = greybel.init
s = scene.Scene.create(0, 0, 200, 100, 2, "ff0000")
s.show
wait(1)
print "init " + r
"#;
const CAPTURE: GameCapture = GameCapture {
    width: 640,
    height: 360,
    frames: false,
};
/// Inside the scene whether the game counts its `y` from the top or the bottom.
const SCENE_PIXEL: (u32, u32) = (100, 180);
const RED: [u8; 4] = [255, 0, 0, 255];

#[test]
fn should_hide_the_init_request_in_a_vanilla_game_terminal() {
    run_game_program_feature_test(env!("CARGO_TARGET_TMPDIR"), &[], |port| async move {
        let source = "#import greybel from \"greybel:util\"\nprint(\"available \" + greybel.init)";
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(port, false, Some(CAPTURE));
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(
            harness.terminal.print_log.borrow().last().unwrap(),
            "available 0"
        );

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: 640,
                height: 360,
            })
            .await
            .expect("a game screenshot");
        let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("vanilla-probe.png");

        std::fs::write(path, &screenshot.png.0).expect("writes the probe screenshot");

        let rows = measure_rows(&decode_png(&screenshot.png.0));

        assert_eq!(rows.len(), 1, "only the program output has text: {rows:?}");
    });
}

#[test]
fn should_keep_the_game_terminal_vanilla_for_a_run_without_the_terminal_extension() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, SCENE_SOURCE)]);

        harness.terminal.keys.borrow_mut().push_back(Key::Char('a'));

        let launch = harness.launch_in_game_with_features(port, Some(CAPTURE), Vec::new());
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert!(
            harness.terminal.keys.borrow().is_empty(),
            "the init prompt reads a key: {output:?}"
        );
        assert!(output.ends_with("init 0"), "{output:?}");
        assert!(
            output.contains("]gb;"),
            "the command line is text: {output:?}"
        );

        let image = decode_screenshot(&mut harness).await;
        let (x, y) = SCENE_PIXEL;

        assert_ne!(pixel(&image, x, y), RED, "no scene is drawn");
    });
}

#[test]
fn should_execute_terminal_extension_commands_for_a_run_with_the_feature_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let mut harness = Harness::new(&[(MAIN, SCENE_SOURCE)]);
        let launch = harness.launch_in_game_with_features(
            port,
            Some(CAPTURE),
            vec![Feature::TerminalExtension],
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;
        let output = harness.terminal.print_log.borrow().join("\n");

        assert_eq!(exit, Ok(Exit::Completion), "{output}");
        assert!(output.ends_with("init 1"), "{output:?}");

        let image = decode_screenshot(&mut harness).await;
        let (x, y) = SCENE_PIXEL;

        assert_eq!(pixel(&image, x, y), RED, "the scene is drawn");
    });
}

async fn decode_screenshot(harness: &mut Harness) -> RgbaImage {
    let screenshot = harness
        .request_on_io(&CaptureGameTerminal {
            width: CAPTURE.width,
            height: CAPTURE.height,
        })
        .await
        .expect("a game screenshot");

    decode_png(&screenshot.png.0)
}
