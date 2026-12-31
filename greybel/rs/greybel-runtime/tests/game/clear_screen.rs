use super::parity::{decode_png, pixel};
use crate::support::clear_screen::{
    COMMAND_PROGRAM, COMMIT_PROGRAM, COOLDOWN_PROGRAM, ClearScreenRecord, DELIVERY_PROGRAM,
    DISCARD_PROGRAM,
};
use crate::support::editor::CaptureGameTerminal;
use crate::support::game::run_game_image_test;

#[test]
fn should_discard_the_unsent_output_at_clear_screen_as_the_simulator() {
    run_game_image_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        // The hook sends pending prints after each 10 ms slice of the program. A fresh game's first `print` can take
        // longer than a slice (Windows on ARM emulates the game), which sends "one" before `clear_screen`; the
        // delivery program runs `print` and `clear_screen` first.
        let (harness, exit) = ClearScreenRecord::run_in_game(port, DELIVERY_PROGRAM).await;

        ClearScreenRecord::assert_delivery(&harness, &exit);

        let (harness, exit) = ClearScreenRecord::run_in_game(port, DISCARD_PROGRAM).await;

        ClearScreenRecord::assert_discard(&harness, &exit);

        let (harness, exit) = ClearScreenRecord::run_in_game(port, COMMAND_PROGRAM).await;

        ClearScreenRecord::assert_commands(&harness, &exit);

        let (mut harness, exit) = ClearScreenRecord::run_in_game(port, COMMIT_PROGRAM).await;

        ClearScreenRecord::assert_commit(&harness, &exit);

        let screenshot = harness
            .request_on_io(&CaptureGameTerminal {
                width: ClearScreenRecord::CAPTURE.width,
                height: ClearScreenRecord::CAPTURE.height,
            })
            .await
            .expect("a game screenshot");

        assert_eq!(
            pixel(&decode_png(&screenshot.png.0), 4, 4),
            [255, 0, 0, 255],
            "the committed scene shows"
        );

        let (_, exit) = ClearScreenRecord::run_in_game(port, COOLDOWN_PROGRAM).await;

        ClearScreenRecord::assert_cooldown(&exit, "Runtime Error: ");
    });
}
