use greyhack_terminal_text::{LineSplitRule, RgbaImage, TerminalImage, TerminalReport};
use greyhack_test_support_client::{TestClient, TestClientOptions};

use super::parity::decode_png;
use crate::support::game::run_game_capture_test;

const WIDTH: u16 = 200;
const HEIGHT: u16 = 80;
/// The game mirror's scrollbar has no counterpart in the simulator image.
const SCROLLBAR_WIDTH: u32 = 20;

#[test]
fn should_hide_text_under_an_opaque_mark_as_the_game_does() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions::with_port(port))
            .await
            .expect("the test-support client connects");

        for (mark, is_visible) in [("555555ff", false), ("55555580", true)] {
            let source = format!("print(\"<size=40><color=#ffffff><mark=#{mark}>1</mark>\")");
            let result = client
                .capture_mirror(&source, WIDTH.into(), HEIGHT.into(), 1)
                .await
                .expect("a game capture");
            let report = TerminalReport::new(
                &[result.output],
                LineSplitRule::Game,
                f32::from(WIDTH),
                f32::from(HEIGHT),
            );
            let game = decode_png(&result.png.expect("the mirror returns a PNG").0);
            let simulator = TerminalImage::draw(report.view(), 1.0);

            // A white digit under the half transparent mark is about 0xaa; the opaque mark's grey is 0x55.
            for (side, image) in [("game", &game), ("simulator", &simulator)] {
                assert_eq!(
                    find_brightest(image) > 0x90,
                    is_visible,
                    "{side}, mark {mark}"
                );
            }
        }
    });
}

fn find_brightest(image: &RgbaImage) -> u8 {
    (0..image.height)
        .flat_map(|y| (0..image.width - SCROLLBAR_WIDTH).map(move |x| (x, y)))
        .map(|(x, y)| {
            let index = ((y * image.width + x) * 4) as usize;

            image.rgba[index..index + 3]
                .iter()
                .copied()
                .min()
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}
