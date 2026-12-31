use std::fmt::Write;

use greyhack_script_window::{CaptureComparison, RgbaImage};

use crate::support::fixtures::ScriptWindowFixture;
use crate::support::parity::{GameCapture, ParityResult};

/// Compares the core's raster of every fixture with the game's capture that `greybel-runtime`'s
/// `game::script_window` test wrote, within each capture's budget, and writes the raster and an overlay of the
/// differences (red) next to it in `target/game-parity/script-window-core`.
#[test]
#[ignore = "needs the game's captures from greybel-runtime's game::script_window test"]
fn should_match_the_game_captures() {
    let folder = GameCapture::folder();
    let overlays = GameCapture::overlay_folder();
    let mut report = Vec::new();
    let mut failures = Vec::new();

    std::fs::create_dir_all(&overlays).expect("the overlay folder");

    for fixture in ScriptWindowFixture::all() {
        for focus in fixture.focuses {
            let stem = fixture.stem(focus);
            let capture = GameCapture::read(&folder, &stem)
                .unwrap_or_else(|| panic!("{}: no capture of {stem}", folder.display()));
            let result = ParityResult::compare(&fixture, focus, &capture);
            let raster = fixture.open(focus).window().expect("the window").draw(1.0);

            std::fs::write(
                overlays.join(format!("{stem}-raster.png")),
                raster.encode_png(),
            )
            .expect("the raster");
            std::fs::write(
                overlays.join(format!("{stem}-overlay.png")),
                result.comparison.overlay.encode_png(),
            )
            .expect("the overlay");

            let budget = ParityResult::find_budget(&stem);

            report.push(format!(
                "{stem}: {} of {} pixels differ ({:.4}), budget {budget}: {:?}{}",
                result.mismatch_count,
                result.pixel_count,
                1.0 - result.comparison.match_share,
                result.split,
                result
                    .widget_mismatches
                    .iter()
                    .fold(String::new(), |mut lines, line| {
                        let _ = write!(lines, "\n  layout mismatch {line}");

                        lines
                    })
            ));

            if result.mismatch_count > budget || !result.widget_mismatches.is_empty() {
                failures.push(stem);
            }
        }
    }

    println!("{}", report.join("\n"));
    assert!(
        failures.is_empty(),
        "{failures:?} differ:\n{}",
        report.join("\n")
    );
}

#[test]
fn should_compare_within_the_tolerance() {
    let image = |pixels: &[[u8; 4]]| RgbaImage {
        width: u32::try_from(pixels.len()).expect("a small image"),
        height: 1,
        rgba: pixels.concat(),
    };
    let raster = image(&[
        [10, 10, 10, 255],
        [100, 100, 100, 255],
        [0, 0, 0, 0],
        [50, 50, 50, 255],
    ]);
    let capture = image(&[
        [18, 2, 10, 255],
        [100, 120, 100, 255],
        [255, 255, 255, 255],
        [50, 50, 50, 255],
    ]);

    let comparison = CaptureComparison::compare(&raster, &capture, CaptureComparison::TOLERANCE)
        .expect("the sizes match");

    assert_eq!(comparison.match_share, 2.0 / 3.0);
    assert_eq!(comparison.overlay.rgba[4..12], [255, 0, 0, 255, 0, 0, 0, 0]);
}

#[test]
fn should_refuse_a_capture_of_another_size() {
    let blank = |width: u32| RgbaImage {
        width,
        height: 1,
        rgba: vec![0; width as usize * 4],
    };

    let mismatch =
        CaptureComparison::compare(&blank(2), &blank(3), 0).expect_err("the sizes differ");

    assert_eq!((mismatch.raster, mismatch.capture), ((2, 1), (3, 1)));
}
