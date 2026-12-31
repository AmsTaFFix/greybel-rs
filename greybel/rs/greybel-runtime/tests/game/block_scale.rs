use std::fmt::Write as _;

use super::parity::{decode_png, measure_rows, pixel};
use crate::support::editor::{CaptureGameTerminal, Exit, GameCapture};
use crate::support::game::run_game_image_test;
use crate::support::{Harness, MAIN};

#[test]
fn should_measure_scaled_block_seams_in_the_game() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let source = "print(\"<size=16.5><scale=1.736>████</scale>\")\nprint(\"<size=16.5><scale=1.9><cspace=-0.95px>████</cspace></scale>\")";
        let mut harness = Harness::new(&[(MAIN, source)]);
        let launch = harness.launch_in_game_with_capture(
            port,
            false,
            Some(GameCapture {
                width: 640,
                height: 360,
                frames: false,
            }),
        );
        let exit = harness.wait_on_io(launch, super::RUN_TIME).await;

        assert_eq!(exit, Ok(Exit::Completion));

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: 640,
                height: 360,
            })
            .await
            .expect("a game screenshot");
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));

        std::fs::write(folder.join("block-scale-game.png"), &screenshot.png.0)
            .expect("writes the block screenshot");

        let image = decode_png(&screenshot.png.0);
        let rows = measure_rows(&image);
        let mut measurements = format!("{rows:#?}");

        assert!(!rows.is_empty(), "the block lines are visible");

        let plain = [23, 40, 57].map(|x| pixel(&image, x, 20)[1]);
        let overlap = [23, 41, 59].map(|x| pixel(&image, x, 45)[1]);

        let _ = write!(
            measurements,
            "\nplain boundaries: {plain:?}\noverlap boundaries: {overlap:?}"
        );

        std::fs::write(folder.join("block-scale-game.txt"), measurements)
            .expect("writes the block measurements");

        assert!(plain.iter().all(|value| *value < 180), "{plain:?}");
        assert!(overlap.iter().all(|value| *value > 200), "{overlap:?}");
    });
}
