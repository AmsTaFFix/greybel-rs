use std::path::Path;
use std::time::Duration;

use greybel_bundler::{AssetBundle, AssetFile};
use greybel_deploy::{DeployFile, DeployPlan, DeploySession};
use greybel_documents::Uri;
use greybel_test_support::game::GameDisplay;
use greybel_test_support::game::headless::{Game, RUN_TIME};
use greybel_test_support::local::run_local;
use greyhack_message_hook_client::protocol::greyhack::ContextDisposalRpc;
use greyhack_message_hook_client::{
    Client, ClientOptions, DeployEnd, DeployEvent, Deployment, GreybelNotification, Subscription,
};
use greyhack_test_support_client::protocol::test_support::{HookStateReply, HookWindowState};
use greyhack_test_support_client::{TestClient, TestClientOptions};

/// Thirty files exceed one deploy input; each stays below Grey Hack's 160,000-character file limit.
pub const FILE_COUNT: usize = 30;
pub const FILE_LENGTH: usize = 150_000;
pub const TITLE: &str = "doom";
pub const PROGRAM_NAME: &str = "ticker";
pub const LONG_TITLE: &str = "a deploy whose title is far wider than the network panel of the game";
pub const LONG_PROGRAM_NAME: &str = "ticker-with-a-name-wider-than-the-network-panel";
pub const TRUNCATION_MARK: &str = " [cut]";
pub const TICKER: &str = r#"for index in range(1, 3000)
	print("tick " + index)
	wait(0.1)
end for"#;
/// Workbench title bars and windows differ from the default computer theme.
pub const THEME: &str = "Workbench";
pub const BASE_THEME: &str = "DefaultTheme";
/// Relative to the capture's right and top edges; negative y is relative to its bottom. These coordinates avoid
/// edge artifacts on windows at fractional positions.
pub const TITLE_PIXEL: (u32, i32) = (120, 10);
pub const VIEWPORT_PIXEL: (u32, i32) = (120, -8);

/// Successful installers close automatically; the close animation lasts 500 ms.
pub const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

pub const REQUEST_TIME: Duration = Duration::from_secs(90);

pub async fn connect_test_client(test_port: u16) -> TestClient {
    TestClient::connect(TestClientOptions {
        request_timeout: REQUEST_TIME,
        ..TestClientOptions::with_port(test_port)
    })
    .await
    .expect("the test-support plugin listens")
}

pub async fn wait_for_hook(
    client: &TestClient,
    condition: impl Fn(&HookStateReply) -> bool,
) -> HookStateReply {
    // Window state changes on the game main thread after client events.
    let deadline = tokio::time::Instant::now() + RUN_TIME;

    loop {
        let state = client.query_hook().await.expect("a state");

        if condition(&state) || tokio::time::Instant::now() > deadline {
            return state;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn await_window_removal(client: &TestClient, id: &str) -> HookStateReply {
    wait_for_hook(client, |state| {
        state.windows.iter().all(|window| window.id != id)
    })
    .await
}

pub fn find_window<'a>(state: &'a HookStateReply, id: &str) -> &'a HookWindowState {
    state
        .windows
        .iter()
        .find(|window| window.id == id)
        .unwrap_or_else(|| panic!("no window {id} in {state:?}"))
}

pub fn create_plan(folder: &str) -> DeployPlan {
    DeployPlan {
        files: (0..FILE_COUNT)
            .map(|index| DeployFile {
                path: format!("{folder}/f{index}.txt"),
                content: format!("{index}").repeat(FILE_LENGTH / format!("{index}").len()),
                is_temporary: false,
            })
            .collect(),
        ..DeployPlan::default()
    }
}

pub fn create_asset_plan(folder: &str) -> DeployPlan {
    DeployPlan {
        assets: Some(AssetBundle {
            ingame_folder: folder.to_owned(),
            project_key: AssetBundle::create_project_key(
                &Uri::parse("file:///project").expect("a folder URI"),
            ),
            files: ["maps/e1m1.txt", "maps/e1m2.txt", "sounds/door.txt"]
                .iter()
                .map(|path| AssetFile {
                    source: Uri::parse(&format!("file:///project/{path}")).expect("a file URI"),
                    path: (*path).to_owned(),
                    content: format!("content of {path}"),
                })
                .collect(),
        }),
        ..DeployPlan::default()
    }
}

pub async fn run_until_prompt(
    deployment: &mut Deployment,
    session: &mut DeploySession,
    last: usize,
) -> String {
    let mut prompt_count = 0;

    loop {
        match deployment.receive(Some(RUN_TIME)).await.expect("an event") {
            DeployEvent::Prompt(line) => {
                prompt_count += 1;

                if prompt_count == last {
                    return line;
                }

                let input = session.respond(&line).expect("an input");

                deployment.send_input(&input).await.expect("sent");
            }
            DeployEvent::Progress(_) => {}
            DeployEvent::Finish(end) => panic!("the deploy ended early: {end:?}"),
        }
    }
}

pub async fn run_to_end(
    deployment: &mut Deployment,
    session: &mut DeploySession,
    prompt: String,
) -> DeployEnd {
    let mut next = Some(prompt);

    loop {
        if let Some(line) = next.take() {
            let input = session.respond(&line).expect("an input");

            deployment.send_input(&input).await.expect("sent");
        }

        match deployment.receive(Some(RUN_TIME)).await.expect("an event") {
            DeployEvent::Prompt(line) => next = Some(line),
            DeployEvent::Progress(_) => {}
            DeployEvent::Finish(end) => return end,
        }
    }
}

pub async fn wait_for_disposal(events: &mut Subscription) -> ContextDisposalRpc<'static> {
    let wait = async {
        loop {
            if let GreybelNotification::ContextDisposalRpc(disposal) =
                events.receive().await.expect("the context runs")
            {
                return disposal;
            }
        }
    };

    tokio::time::timeout(RUN_TIME, wait)
        .await
        .expect("the context is disposed in time")
}

pub fn run_game_desktop_test<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(Client, u16) -> F,
) {
    run_game_desktop_test_with_port(folder, |client, test_port, _| test(client, test_port));
}

pub fn run_game_desktop_test_with_port<F: Future<Output = ()>>(
    folder: impl AsRef<Path>,
    test: impl FnOnce(Client, u16, u16) -> F,
) {
    run_local(async {
        let (game, client) =
            Game::start_with_display_and_player(folder, GameDisplay::Offscreen).await;

        test(client, game.test_port(), game.port()).await;
    });
}

pub async fn connect_hook_client(port: u16) -> Client {
    Client::connect(ClientOptions::with_port(port))
        .await
        .expect("the hook listens")
}
