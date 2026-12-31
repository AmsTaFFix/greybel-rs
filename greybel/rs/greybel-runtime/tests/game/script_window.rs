use std::path::{Path, PathBuf};
use std::time::Duration;

use greyhack_test_support_client::protocol::test_support::{
    ImageArea, ScriptWidgetArea, ScriptWindowImageReply,
};
use greyhack_test_support_client::{TestClient, TestClientOptions};
use serde_json::{Value, json};

use super::parity::decode_png;
use crate::support::game::run_game_capture_test;

const REQUEST_TIME: Duration = Duration::from_secs(120);
const DEFAULT_THEME: &str = "DefaultTheme";

struct ScriptWindowFixture {
    name: &'static str,
    source: &'static str,
    focuses: &'static [&'static str],
    size: (u32, u32),
}

const FIXTURES: [ScriptWindowFixture; 9] = [
    ScriptWindowFixture {
        name: "empty",
        source: include_str!("script_window/empty.src"),
        focuses: &[""],
        size: (300, 200),
    },
    ScriptWindowFixture {
        name: "widgets",
        source: include_str!("script_window/widgets.src"),
        focuses: &[""],
        size: (420, 720),
    },
    ScriptWindowFixture {
        name: "colors",
        source: include_str!("script_window/colors.src"),
        focuses: &[""],
        size: (400, 360),
    },
    ScriptWindowFixture {
        name: "states",
        source: include_str!("script_window/states.src"),
        focuses: &[""],
        size: (400, 420),
    },
    ScriptWindowFixture {
        name: "focus",
        source: include_str!("script_window/focus.src"),
        focuses: &["input", "button", "checkbox"],
        size: (360, 260),
    },
    ScriptWindowFixture {
        name: "wrap",
        source: include_str!("script_window/wrap.src"),
        focuses: &[""],
        size: (260, 320),
    },
    ScriptWindowFixture {
        name: "progress",
        source: include_str!("script_window/progress.src"),
        focuses: &[""],
        size: (320, 240),
    },
    ScriptWindowFixture {
        name: "items",
        source: include_str!("script_window/items.src"),
        focuses: &["", "dropdown"],
        size: (360, 420),
    },
    ScriptWindowFixture {
        name: "textarea",
        source: include_str!("script_window/textarea.src"),
        focuses: &[""],
        size: (360, 300),
    },
];

#[test]
fn should_capture_the_games_script_window_for_every_fixture() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions {
            request_timeout: REQUEST_TIME,
            ..TestClientOptions::with_port(port)
        })
        .await
        .expect("the test-support client connects");
        let folder = ScriptWindowFixture::create_output_folder();

        // The game copies share the player's saved theme; `script-window.json` measures the default one.
        client
            .apply_theme(DEFAULT_THEME)
            .await
            .expect("the default theme applies");

        for fixture in &FIXTURES {
            let pid = client
                .run_in_player_terminal(fixture.source, &format!("gui_{}", fixture.name))
                .await
                .expect("the program runs in a Terminal window")
                .pid;

            for focus in fixture.focuses {
                let capture = fixture.capture(&client, pid, focus).await;

                fixture.check(focus, &capture);
                fixture.write(&folder, focus, &capture);
            }

            client
                .close_player_terminal(pid)
                .await
                .expect("the Terminal window closes");
        }

        client.shutdown();
    });
}

impl ScriptWindowFixture {
    const CAPTURE_ATTEMPTS: usize = 20;
    const CAPTURE_INTERVAL: Duration = Duration::from_millis(250);
    const GLOW_PIXELS: u32 = 8;

    /// uDialog's opening animation can still scale the dialog after the plugin's fixed delay.
    async fn capture(&self, client: &TestClient, pid: i32, focus: &str) -> ScriptWindowImageReply {
        for _ in 1..Self::CAPTURE_ATTEMPTS {
            let capture = self.request_capture(client, pid, focus).await;

            if capture.screen.width == capture.dialog.width + 2 * Self::GLOW_PIXELS
                && capture.screen.height == capture.dialog.height + 2 * Self::GLOW_PIXELS
            {
                return capture;
            }

            tokio::time::sleep(Self::CAPTURE_INTERVAL).await;
        }

        self.request_capture(client, pid, focus).await
    }

    async fn request_capture(
        &self,
        client: &TestClient,
        pid: i32,
        focus: &str,
    ) -> ScriptWindowImageReply {
        client
            .capture_script_window(pid, self.name, focus)
            .await
            .unwrap_or_else(|error| panic!("{}: the window shows: {error}", self.name))
    }

    fn check(&self, focus: &str, capture: &ScriptWindowImageReply) {
        let image = decode_png(&capture.png.0);
        let widget = |id: &str| -> &ScriptWidgetArea {
            capture
                .widgets
                .iter()
                .find(|widget| widget.id == id)
                .unwrap_or_else(|| panic!("{}: no widget {id}", self.name))
        };

        assert_eq!(capture.title, self.name);
        assert_eq!(
            (image.width, image.height),
            (capture.screen.width, capture.screen.height),
            "{}: the image is the captured screen area",
            self.name
        );
        assert_eq!(
            (capture.dialog.width, capture.dialog.height),
            self.size,
            "{}: the dialog has the window's size",
            self.name
        );
        assert!(
            capture
                .widgets
                .iter()
                .all(|widget| widget.is_focused == (widget.id == focus)),
            "{}: only {focus:?} has the focus: {:?}",
            self.name,
            capture.widgets
        );

        match self.name {
            "empty" => assert!(capture.widgets.is_empty()),
            "widgets" => assert_eq!(
                capture
                    .widgets
                    .iter()
                    .map(|widget| (widget.kind.as_str(), widget.parent.as_str()))
                    .collect::<Vec<_>>(),
                [
                    ("Label", ""),
                    ("Button", ""),
                    ("Input", ""),
                    ("Password", ""),
                    ("Checkbox", ""),
                    ("Dropdown", ""),
                    ("List", ""),
                    ("Progress", ""),
                    ("Row", ""),
                    ("Button", "row"),
                    ("Button", "row"),
                    ("Column", ""),
                    ("Label", "column"),
                    ("Label", "column"),
                    ("TextArea", ""),
                ]
            ),
            "states" => {
                assert!(!widget("hidden").is_visible);
                assert!(
                    ["button", "input", "checkbox", "dropdown"]
                        .iter()
                        .all(|id| !widget(id).is_enabled)
                );
                assert!(
                    widget("before").area.y + widget("before").area.height
                        <= widget("after").area.y
                );
            }
            _ => {}
        }
    }

    fn write(&self, folder: &Path, focus: &str, capture: &ScriptWindowImageReply) {
        let stem = if focus.is_empty() {
            self.name.to_owned()
        } else {
            format!("{}-{focus}", self.name)
        };
        let areas = json!({
            "fixture": self.name,
            "focus": focus,
            "title": capture.title,
            "size": [self.size.0, self.size.1],
            "screen": Self::to_json(&capture.screen),
            "dialog": Self::to_json(&capture.dialog),
            "content": Self::to_json(&capture.content),
            "widgets": capture.widgets.iter().map(|widget| json!({
                "id": widget.id,
                "kind": widget.kind,
                "parent": widget.parent,
                "area": Self::to_json(&widget.area),
                "isVisible": widget.is_visible,
                "isEnabled": widget.is_enabled,
                "isFocused": widget.is_focused,
            })).collect::<Vec<Value>>(),
        });

        std::fs::write(folder.join(format!("{stem}.png")), &capture.png.0)
            .expect("the capture writes");
        std::fs::write(
            folder.join(format!("{stem}.json")),
            serde_json::to_string_pretty(&areas).expect("the areas serialize") + "\n",
        )
        .expect("the areas write");
    }

    fn to_json(area: &ImageArea) -> Value {
        json!([area.x, area.y, area.width, area.height])
    }

    fn create_output_folder() -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("target/game-parity/script-window");

        std::fs::create_dir_all(&folder).expect("the capture folder");

        folder
    }
}
