use greybel_mcp::ServerOptions;
use greybel_test_support::port::PortProbe;
use serde_json::{Value, json};

use crate::support::run::start_single_player_hook;
use crate::support::setup::FakeGame;
use crate::support::{Client, create_options, run};

fn find_check<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|check| check["id"] == id))
        .unwrap_or_else(|| panic!("the report has {id}: {report:#}"))
}

#[test]
fn should_report_the_setup_of_a_game_without_changing_it() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call("doctor", json!({ "game": game.path().to_string_lossy() }))
            .await;
        let report: Value = serde_json::from_str(&text).expect("JSON");
        let hook = find_check(&report, "hook");

        assert!(!is_error, "{text}");
        assert_eq!(find_check(&report, "bepinex")["state"], "ok");
        assert_eq!(hook["state"], "problem");
        assert!(hook["fix"].get("install-hook").is_some(), "{text}");
        assert_eq!(find_check(&report, "hook-connection")["area"], "hook");
        assert_eq!(
            report["mcpGameAccessText"],
            "This MCP server runs programs only in the simulated world: `run` with `in_game`, `import_into_game`, \
             `doctor_fix` and `game` need a server started with `greybel mcp --allow-game`."
        );
        assert!(
            !game
                .path()
                .join("BepInEx/plugins/GreyHackMessageHook5.dll")
                .exists()
        );
    });
}

#[test]
fn should_say_that_the_hook_on_the_servers_port_belongs_to_another_game() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);
    let hook = start_single_player_hook();
    let port = hook.port;

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port,
            ..create_options()
        })
        .await;
        let (text, _) = client
            .call("doctor", json!({ "game": game.path().to_string_lossy() }))
            .await;
        let report: Value = serde_json::from_str(&text).expect("JSON");
        let connection = find_check(&report, "hook-connection");

        assert_eq!(connection["state"], "warning", "{text}");
        assert_eq!(
            connection["detail"],
            format!(
                "The message hook responds on port {port} (this MCP server's `--port`) in Grey Hack 0.9. Grey Hack in \
                 {} isn't running, so the game that responds is another installation than the one the checks above \
                 describe.",
                game.path().display()
            ),
            "{text}"
        );
    });
}

#[test]
fn should_check_the_hook_on_the_port_in_game_runs_use() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);
    let port = PortProbe::find();

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port,
            ..create_options()
        })
        .await;
        let (text, _) = client
            .call("doctor", json!({ "game": game.path().to_string_lossy() }))
            .await;
        let report: Value = serde_json::from_str(&text).expect("JSON");

        assert_eq!(
            find_check(&report, "hook-connection")["detail"],
            format!(
                "Grey Hack isn't running, so nothing responds on port {port} (this MCP server's `--port`)."
            )
        );
        assert!(
            report["mcpGameText"]
                .as_str()
                .is_some_and(|text| text.starts_with(&format!(
                    "In-game runs of this server use the message hook on port {port},"
                ))),
            "{text}"
        );
        assert!(report.get("mcpGameAccessText").is_none(), "{text}");
    });
}

#[test]
fn should_apply_a_fix_of_the_report_and_return_the_new_report() {
    let game = FakeGame::new(&["BepInEx/core/BepInEx.dll"]);

    std::fs::create_dir_all(game.path().join("BepInEx/config")).expect("the settings folder");
    std::fs::write(
        game.path().join("BepInEx/config/GreyHackMessageHook.cfg"),
        "[General]\n\nFeatures = \n",
    )
    .expect("the settings");

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            port: PortProbe::find(),
            ..create_options()
        })
        .await;
        let folder = game.path().to_string_lossy().into_owned();
        let (text, is_error) = client
            .call(
                "doctor_fix",
                json!({ "fix": "set-features", "game": folder }),
            )
            .await;
        let report: Value =
            serde_json::from_str(&text[text.find('{').expect("the report")..]).expect("JSON");
        let (absent, is_absent_error) = client
            .call(
                "doctor_fix",
                json!({ "fix": "set-features", "game": folder }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(
            text.starts_with("Set features to 'terminal-extension' in "),
            "{text}"
        );
        assert_eq!(find_check(&report, "features")["state"], "ok");
        assert!(is_absent_error);
        assert!(
            absent.starts_with(
                "No check of `doctor` has the fix `set-features`; the report's fixes are: "
            ),
            "{absent}"
        );
    });
}

#[test]
fn should_set_the_port_and_the_features_and_remove_the_hook_of_a_game() {
    let game = FakeGame::new(&[
        "BepInEx/core/BepInEx.dll",
        "BepInEx/plugins/GreyHackMessageHook5.dll",
    ]);

    run(async {
        let mut client = Client::connect(ServerOptions {
            allow_game: true,
            ..create_options()
        })
        .await;
        let folder = game.path().to_string_lossy().into_owned();
        let (port, is_port_error) = client
            .call(
                "game",
                json!({ "action": "set_port", "port": 7788, "game": folder }),
            )
            .await;
        let (features, is_features_error) = client
            .call(
                "game",
                json!({ "action": "set_features", "features": [], "game": folder }),
            )
            .await;
        let (removal, is_removal_error) = client
            .call("game", json!({ "action": "remove_hook", "game": folder }))
            .await;
        let (missing_bepinex_error, is_missing_bepinex_error) = client
            .call(
                "game",
                json!({ "action": "install_bepinex", "game": folder }),
            )
            .await;

        assert!(!is_port_error, "{port}");
        assert!(port.contains("\"port\": 7788"), "{port}");
        assert!(!is_features_error, "{features}");
        assert!(features.contains("\"features\": []"), "{features}");
        assert!(!is_removal_error, "{removal}");
        assert!(removal.contains("\"NoHook\": {}"), "{removal}");
        assert!(
            !game
                .path()
                .join("BepInEx/plugins/GreyHackMessageHook5.dll")
                .exists()
        );
        assert!(is_missing_bepinex_error);
        assert_eq!(
            missing_bepinex_error,
            "`install_bepinex` needs `bepinex`: 5 (stable, recommended) or 6 (beta)."
        );
    });
}
