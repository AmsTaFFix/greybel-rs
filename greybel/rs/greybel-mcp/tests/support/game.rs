use std::time::Duration;

use greybel_mcp::ServerOptions;
use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::Game;
use greyhack_test_support_client::{TestClient, TestClientOptions};

use super::{create_options, run};

pub const TEXT_FRAME_CODE: &str =
    "for i in range(1, 15)\n\tprint(\"Frame \" + i, true)\n\twait(0.2)\nend for";

pub const SCENE_FRAME_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["000000", "ff0000"])
view = scene.Scene.create(0, 0, 200, 100, 1, "000000")
t0 = time
while time - t0 < 3
	view.add_rectangle(floor((time - t0) * 50), 10, 2, 20, "ff0000")
	view.show
	wait(0.05)
end while"#;

pub fn run_with_game<F: Future<Output = ()>>(test: impl FnOnce(ServerOptions) -> F) {
    run(async {
        let (game, client) = Game::start_with_display_and_player(
            env!("CARGO_TARGET_TMPDIR"),
            GameDisplay::Offscreen,
        )
        .await;

        client.shutdown().await;
        test(ServerOptions {
            allow_game: true,
            port: game.port(),
            ..create_options()
        })
        .await;
    });
}

/// Every frame of the game takes `frame`, as on macOS while its window is behind other windows.
pub fn run_with_game_frame_interval<F: Future<Output = ()>>(
    frame: Duration,
    test: impl FnOnce(ServerOptions) -> F,
) {
    run(async {
        let (game, client) = Game::start_with_display_and_player(
            env!("CARGO_TARGET_TMPDIR"),
            GameDisplay::Offscreen,
        )
        .await;
        let test_client = TestClient::connect(TestClientOptions::with_port(game.test_port()))
            .await
            .expect("the test-support client connects");

        test_client
            .pace_frames(frame)
            .await
            .expect("the game's frames slow down");
        client.shutdown().await;
        test(ServerOptions {
            allow_game: true,
            port: game.port(),
            ..create_options()
        })
        .await;
        test_client.shutdown();
    });
}

pub fn run_with_game_window_cover<F: Future<Output = ()>>(
    test: impl FnOnce(ServerOptions, TestClient) -> F,
) {
    run_with_test_client(
        async |test_client| {
            test_client
                .cover_window(true)
                .await
                .expect("the hook reports the window covered");
        },
        test,
    );
}

pub fn run_with_visible_game<F: Future<Output = ()>>(
    test: impl FnOnce(ServerOptions, TestClient) -> F,
) {
    run_with_test_client(async |_| {}, test);
}

fn run_with_test_client<F: Future<Output = ()>>(
    prepare: impl AsyncFnOnce(&TestClient),
    test: impl FnOnce(ServerOptions, TestClient) -> F,
) {
    run(async {
        let (game, client) = Game::start_with_display_and_player(
            env!("CARGO_TARGET_TMPDIR"),
            GameDisplay::Offscreen,
        )
        .await;
        let test_client = TestClient::connect(TestClientOptions::with_port(game.test_port()))
            .await
            .expect("the test-support client connects");

        prepare(&test_client).await;
        client.shutdown().await;
        test(
            ServerOptions {
                allow_game: true,
                port: game.port(),
                ..create_options()
            },
            test_client.clone(),
        )
        .await;
        test_client.shutdown();
    });
}

pub fn count_game_frame_images(text: &str) -> usize {
    text.split_once("Frames drawn by Grey Hack: ")
        .and_then(|(_, tail)| tail.split_once(" of "))
        .and_then(|(count, _)| count.parse().ok())
        .unwrap_or(0)
}
