use std::time::Duration;

use greybel_deploy::{DeployScript, DeploySession};
use greybel_test_support::game::headless::RUN_TIME;
use greyhack_message_hook_client::protocol::GreybelNotification;
use greyhack_message_hook_client::{ContextOptions, DeployEvent};

use crate::support::hook_desktop::{
    BASE_THEME, CLOSE_TIMEOUT, LONG_PROGRAM_NAME, LONG_TITLE, PROGRAM_NAME, THEME, TICKER, TITLE,
    TITLE_PIXEL, TRUNCATION_MARK, VIEWPORT_PIXEL, await_window_removal, connect_hook_client,
    connect_test_client, create_asset_plan, create_plan, find_window, run_game_desktop_test,
    run_game_desktop_test_with_port, run_to_end, run_until_prompt, wait_for_disposal,
    wait_for_hook,
};
use crate::support::window_image::WindowImage;

#[test]
fn should_show_the_hook_details_in_the_tray_panel_and_close_it_on_a_second_click() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let idle = client.query_hook().await.expect("a state");

        WindowImage::save(
            "tray-icon",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let open = client.open_hook_panel().await.expect("a state");

        WindowImage::save(
            "tray-panel",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let after_close = client.open_hook_panel().await.expect("a state");

        hook.shutdown().await;

        assert!(idle.has_tray && idle.badge.is_empty(), "{idle:?}");
        assert!(idle.panel.is_empty(), "{idle:?}");
        assert_eq!(open.panel[0], "Greybel message hook", "{open:?}");
        assert!(
            open.panel[2].starts_with("Grey Hack ") && open.panel[2].ends_with(" · single-player"),
            "{open:?}"
        );
        assert!(open.panel[3].starts_with("Protocol greyhack "), "{open:?}");
        assert!(
            open.panel[4].starts_with("Listening on 127.0.0.1:")
                && open.panel[4].contains(" connection"),
            "{open:?}"
        );
        assert!(open.panel[5].starts_with("Features: "), "{open:?}");
        assert!(
            open.panel
                .iter()
                .all(|line| !line.contains(TRUNCATION_MARK)),
            "{open:?}"
        );
        assert_eq!(open.panel[6..], ["Ongoing jobs", "No ongoing jobs"]);
        assert!(open.jobs.is_empty(), "{open:?}");
        assert!(open.windows.is_empty(), "{open:?}");
        assert!(after_close.panel.is_empty(), "{after_close:?}");
    });
}

#[test]
fn should_show_every_tray_panel_line_uncut_with_long_job_names_in_two_themes() {
    run_game_desktop_test_with_port(
        env!("CARGO_TARGET_TMPDIR"),
        |hook, test_port, port| async move {
            let client = connect_test_client(test_port).await;
            // A second connection exercises the plural address suffix.
            let second = connect_hook_client(port).await;
            let mut session = DeploySession::new(create_plan("/root/hookui-long"));
            let mut deployment = hook
                .start_deployment(DeployScript::CODE, &session.arguments(), Some(LONG_TITLE))
                .await
                .expect("a deployment");
            let prompt = run_until_prompt(&mut deployment, &mut session, 2).await;
            let mut options = ContextOptions::new(TICKER, "/project/ticker.src", "/project");

            options.debug_mode = false;
            options.program_name = LONG_PROGRAM_NAME.to_owned();

            let context = hook.create_context(options).await.expect("a context");

            tokio::time::sleep(Duration::from_secs(2)).await;

            let mut panels = Vec::new();

            for (theme, name) in [
                (BASE_THEME, "tray-panel-long-default-theme"),
                (THEME, "tray-panel-long-theme"),
            ] {
                client.apply_theme(theme).await.expect("applied");

                let panel = client.open_hook_panel().await.expect("a state");

                WindowImage::save(
                    name,
                    &client.capture_desktop("tray").await.expect("an image"),
                );
                client.open_hook_panel().await.expect("a state");
                panels.push(panel);
            }

            context.dispose().await.expect("disposed");
            run_to_end(&mut deployment, &mut session, prompt).await;
            second.shutdown().await;
            hook.shutdown().await;

            for panel in &panels {
                assert!(
                    panel.panel[4].starts_with("Listening on 127.0.0.1:")
                        && panel.panel[4].ends_with(" · 2 connections"),
                    "{panel:?}"
                );
                assert!(
                    panel
                        .panel
                        .iter()
                        .chain(&panel.jobs)
                        .all(|line| !line.contains(TRUNCATION_MARK)),
                    "{panel:?}"
                );
                assert_eq!(panel.jobs.len(), 2, "{panel:?}");
                assert!(
                    panel
                        .jobs
                        .iter()
                        .any(|job| job.starts_with(&format!("{LONG_TITLE} · "))),
                    "{panel:?}"
                );
                assert!(
                    panel
                        .jobs
                        .iter()
                        .any(|job| job.starts_with(&format!("{LONG_PROGRAM_NAME} · Running · "))),
                    "{panel:?}"
                );
            }
        },
    );
}

#[test]
fn should_show_a_deploy_in_its_installer_and_the_tray_panel_and_close_it_at_the_end() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut session = DeploySession::new(create_plan("/root/hookui"));
        let mut deployment = hook
            .start_deployment(DeployScript::CODE, &session.arguments(), Some(TITLE))
            .await
            .expect("a deployment");
        let window = format!("installer:{}", deployment.id());
        let prompt = run_until_prompt(&mut deployment, &mut session, 2).await;
        let during_deploy = client.query_hook().await.expect("a state");

        WindowImage::save(
            "installer-writes",
            &client.capture_desktop(&window).await.expect("an image"),
        );
        WindowImage::save(
            "tray-badge",
            &client.capture_desktop("tray").await.expect("an image"),
        );
        WindowImage::save(
            "desktop-during-deploy",
            &client.capture_desktop("").await.expect("an image"),
        );

        let panel = client.open_hook_panel().await.expect("a state");

        WindowImage::save(
            "tray-panel-deploy",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let after_focus = client.press_hook_panel_entry(TITLE).await.expect("a state");
        let end = run_to_end(&mut deployment, &mut session, prompt).await;
        let start = tokio::time::Instant::now();
        let after_close = await_window_removal(&client, &window).await;
        let close_time = start.elapsed();

        hook.shutdown().await;

        let installer = find_window(&during_deploy, &window);

        assert_eq!(installer.title, "Greybel installer · doom");
        assert_eq!(
            installer.lines[..4],
            ["Check assets", "No assets", "Delete removed", "No assets"]
        );
        assert_eq!(installer.lines[4], "Write files");
        assert!(
            installer.lines[5].ends_with(" of 30 written"),
            "{installer:?}"
        );
        assert_eq!(
            installer.lines[6..],
            ["Compile", "Nothing to compile", "Finish", "Waiting"]
        );
        assert_eq!(installer.buttons, ["Cancel"]);
        assert_eq!(during_deploy.badge, "1");
        assert!(during_deploy.taskbar.is_empty(), "{during_deploy:?}");
        assert_eq!(panel.jobs.len(), 1, "{panel:?}");
        assert!(
            panel.jobs[0].starts_with("doom · ") && panel.jobs[0].ends_with(" of 30 written"),
            "{panel:?}"
        );
        assert!(after_focus.panel.is_empty(), "{after_focus:?}");
        assert_eq!(
            after_focus.windows.last().map(|entry| &entry.id),
            Some(&window)
        );
        assert_eq!(end.error_message, "");
        assert!(close_time < CLOSE_TIMEOUT, "{close_time:?}");
        assert!(after_close.windows.is_empty(), "{after_close:?}");
        assert!(after_close.badge.is_empty(), "{after_close:?}");
    });
}

#[test]
fn should_show_the_asset_steps_of_a_deploy_with_and_without_uploads() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        // A unique folder prevents file matches from earlier tests.
        let folder = format!(
            "/root/hookui-assets-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("a time")
                .as_millis()
        );
        let mut states = Vec::new();

        for name in ["installer-assets-written", "installer-assets-unchanged"] {
            let mut session = DeploySession::new(create_asset_plan(&folder));
            let mut deployment = hook
                .start_deployment(DeployScript::CODE, &session.arguments(), Some("assets"))
                .await
                .expect("a deployment");
            let window = format!("installer:{}", deployment.id());
            // The last prompt: the script has finished and waits for Greybel's last input.
            let prompt = run_until_prompt(&mut deployment, &mut session, 3).await;
            // The installer shows the script's last steps on the game's main thread, after the prompt.
            let state = wait_for_hook(&client, |state| {
                state.windows.iter().any(|entry| {
                    entry.id == window && entry.lines.last().is_some_and(|line| line == "Finishing")
                })
            })
            .await;

            WindowImage::save(
                name,
                &client.capture_desktop(&window).await.expect("an image"),
            );

            let end = run_to_end(&mut deployment, &mut session, prompt).await;

            assert_eq!(end.error_message, "");
            await_window_removal(&client, &window).await;
            states.push(find_window(&state, &window).lines.clone());
        }

        hook.shutdown().await;

        assert_eq!(
            states,
            [
                [
                    "Check assets",
                    "0 unchanged · 3 to write",
                    "Delete removed",
                    "None",
                    "Write files",
                    "3 written",
                    "Compile",
                    "Nothing to compile",
                    "Finish",
                    "Finishing"
                ],
                [
                    "Check assets",
                    "3 unchanged · 0 to write",
                    "Delete removed",
                    "None",
                    "Write files",
                    "Nothing to write",
                    "Compile",
                    "Nothing to compile",
                    "Finish",
                    "Finishing"
                ]
            ]
        );
    });
}

#[test]
fn should_stop_a_deploy_from_the_installer_cancel_and_keep_it_open() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut session = DeploySession::new(create_plan("/root/hookui-cancel"));
        let mut deployment = hook
            .start_deployment(DeployScript::CODE, &session.arguments(), None)
            .await
            .expect("a deployment");
        let window = format!("installer:{}", deployment.id());
        let _prompt = run_until_prompt(&mut deployment, &mut session, 2).await;

        client
            .press_hook_button(&window, "Cancel")
            .await
            .expect("pressed");

        let end = loop {
            if let DeployEvent::Finish(end) =
                deployment.receive(Some(RUN_TIME)).await.expect("an event")
            {
                break end;
            }
        };
        let after_cancel = wait_for_hook(&client, |state| {
            state
                .windows
                .iter()
                .any(|entry| entry.id == window && entry.buttons == ["Close"])
        })
        .await;

        WindowImage::save(
            "installer-cancelled",
            &client.capture_desktop(&window).await.expect("an image"),
        );
        tokio::time::sleep(CLOSE_TIMEOUT).await;

        let later = client.query_hook().await.expect("a state");
        let after_close = client
            .press_hook_button(&window, "Close")
            .await
            .expect("pressed");
        let after_end = await_window_removal(&client, &window).await;

        hook.shutdown().await;

        let installer = find_window(&after_cancel, &window);

        assert_eq!(end.error_message, "The deploy session was stopped");
        assert_eq!(installer.title, "Greybel installer");
        assert_eq!(installer.lines[4..6], ["Write files", "Stopped"]);
        assert_eq!(
            installer.lines[8..],
            ["Finish", "The deploy session was stopped"]
        );
        assert_eq!(installer.buttons, ["Close"]);
        assert!(!find_window(&later, &window).is_closing, "{later:?}");
        assert!(
            find_window(&after_close, &window).is_closing,
            "{after_close:?}"
        );
        assert!(after_end.windows.is_empty(), "{after_end:?}");
    });
}

#[test]
fn should_end_a_paused_program_when_its_connection_closes() {
    run_game_desktop_test_with_port(
        env!("CARGO_TARGET_TMPDIR"),
        |hook, test_port, port| async move {
            let client = connect_test_client(test_port).await;
            let idle_processes = client.player_state().await.expect("a state").processes;
            let runtime = connect_hook_client(port).await;
            let mut options =
                ContextOptions::new("x = 6 * 7\ndebugger", "/project/paused.src", "/project");

            options.debug_mode = false;
            options.program_name = PROGRAM_NAME.to_owned();

            let context = runtime.create_context(options).await.expect("a context");
            let mut events = context.events();

            tokio::time::timeout(RUN_TIME, async {
                loop {
                    let event = events.receive().await.expect("the context runs");

                    if matches!(event, GreybelNotification::ContextBreakpointRpc(_)) {
                        return;
                    }
                }
            })
            .await
            .expect("the program stops at debugger");

            let paused = client.query_hook().await.expect("a state");
            let paused_processes = client.player_state().await.expect("a state").processes;

            drop(events);
            drop(context);
            drop(runtime);

            let ended = wait_for_hook(&client, |state| state.badge.is_empty()).await;
            let panel = client.open_hook_panel().await.expect("a state");
            let ended_processes = client.player_state().await.expect("a state").processes;

            client.open_hook_panel().await.expect("a state");
            hook.shutdown().await;

            assert_eq!(paused.badge, "1", "{paused:?}");
            assert_eq!(paused_processes, idle_processes + 1);
            assert!(ended.badge.is_empty(), "{ended:?}");
            assert!(panel.jobs.is_empty(), "{panel:?}");
            assert_eq!(ended_processes, idle_processes);
        },
    );
}

#[test]
fn should_open_a_run_monitor_from_the_tray_panel_with_the_window_animations() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let mut options = ContextOptions::new(TICKER, "/project/ticker.src", "/project");

        options.debug_mode = false;
        options.program_name = PROGRAM_NAME.to_owned();

        let context = hook.create_context(options).await.expect("a context");
        let mut events = context.events();
        let window = format!("run:{}", context.id());

        tokio::time::sleep(Duration::from_secs(2)).await;

        let panel = client.open_hook_panel().await.expect("a state");

        WindowImage::save(
            "tray-panel-run",
            &client.capture_desktop("tray").await.expect("an image"),
        );

        let after_open = client
            .press_hook_panel_entry(PROGRAM_NAME)
            .await
            .expect("a state");
        // The animations follow the wall clock, so a long frame of a loaded machine can end one before any capture.
        let during_run = wait_for_hook(&client, |state| {
            state
                .windows
                .iter()
                .any(|entry| entry.id == window && (entry.scale, entry.alpha) == (1.0, 1.0))
        })
        .await;

        WindowImage::save(
            "run-monitor",
            &client.capture_desktop(&window).await.expect("an image"),
        );

        let after_collapse = client
            .press_hook_button(&window, "Collapse")
            .await
            .expect("pressed");

        let after_expand = client
            .press_hook_button(&window, "Collapse")
            .await
            .expect("pressed");

        client
            .press_hook_button(&window, "Stop")
            .await
            .expect("pressed");

        let disposal = wait_for_disposal(&mut events).await;
        let after_stop = wait_for_hook(&client, |state| {
            state
                .windows
                .iter()
                .any(|entry| entry.id == window && entry.buttons == ["Close"])
        })
        .await;

        WindowImage::save(
            "run-monitor-stopped",
            &client.capture_desktop(&window).await.expect("an image"),
        );

        let after_close = client
            .press_hook_button(&window, "Close")
            .await
            .expect("pressed");
        let after_end = await_window_removal(&client, &window).await;

        hook.shutdown().await;

        assert_eq!(panel.badge, "1");
        assert_eq!(panel.jobs.len(), 1, "{panel:?}");
        assert!(
            panel.jobs[0].starts_with("ticker · Running · "),
            "{panel:?}"
        );
        assert!(after_open.panel.is_empty(), "{after_open:?}");
        assert_eq!(find_window(&after_open, &window).animation, "Grow");

        let monitor = find_window(&during_run, &window);

        assert_eq!(monitor.title, "Greybel · ticker");
        assert!(monitor.lines[0].starts_with("Running · "), "{monitor:?}");
        assert_eq!(monitor.buttons, ["Stop"]);
        assert_eq!((monitor.scale, monitor.alpha), (1.0, 1.0));
        assert!(find_window(&after_collapse, &window).is_collapsed);
        assert!(!find_window(&after_expand, &window).is_collapsed);
        assert_eq!(disposal.context_id, context.id());

        let monitor = find_window(&after_stop, &window);

        assert!(monitor.lines[0].starts_with("Ended · "), "{monitor:?}");
        assert_eq!(monitor.buttons, ["Close"]);
        assert!(after_stop.badge.is_empty(), "{after_stop:?}");

        let monitor = find_window(&after_close, &window);

        assert!(monitor.is_closing, "{monitor:?}");
        assert_eq!(monitor.animation, "Close");
        assert!(after_end.windows.is_empty(), "{after_end:?}");
    });
}

#[test]
fn should_color_greybel_windows_and_the_tray_panel_in_the_applied_theme() {
    run_game_desktop_test(env!("CARGO_TARGET_TMPDIR"), |hook, test_port| async move {
        let client = connect_test_client(test_port).await;
        let pid = client
            .run_in_player_terminal("print(1)", "theme")
            .await
            .expect("a terminal")
            .pid;
        let mut session = DeploySession::new(create_plan("/root/hookui-theme"));
        let mut deployment = hook
            .start_deployment(DeployScript::CODE, &session.arguments(), Some(TITLE))
            .await
            .expect("a deployment");
        let window = format!("installer:{}", deployment.id());
        let prompt = run_until_prompt(&mut deployment, &mut session, 2).await;

        client.apply_theme(BASE_THEME).await.expect("applied");

        let before = client.capture_desktop(&window).await.expect("an image");

        client.open_hook_panel().await.expect("a state");

        let panel_before = client.capture_desktop("tray").await.expect("an image");

        client.apply_theme(THEME).await.expect("applied");

        let panel = client.capture_desktop("tray").await.expect("an image");
        // The open panel overlays the terminal's title bar.
        let after_close = client.open_hook_panel().await.expect("a state");
        let installer = client.capture_desktop(&window).await.expect("an image");
        let terminal = client
            .capture_player_terminal(pid, "Terminal")
            .await
            .expect("an image");

        WindowImage::save("installer-default-theme", &before);
        WindowImage::save("installer-theme", &installer);
        WindowImage::save("tray-panel-default-theme", &panel_before);
        WindowImage::save("tray-panel-theme", &panel);
        WindowImage::save("terminal-theme", &terminal);

        run_to_end(&mut deployment, &mut session, prompt).await;
        client.close_player_terminal(pid).await.expect("closed");
        hook.shutdown().await;

        for (right, top) in [TITLE_PIXEL, VIEWPORT_PIXEL] {
            let pixel = WindowImage::read_edge_pixel(&installer, right, top);

            assert_eq!(pixel, WindowImage::read_edge_pixel(&terminal, right, top));
            assert_ne!(pixel, WindowImage::read_edge_pixel(&before, right, top));
        }

        assert!(after_close.panel.is_empty(), "{after_close:?}");

        let pixels = WindowImage::read_content(&panel).len();

        assert!(
            WindowImage::count_differences(&panel, &panel_before) > pixels / 4,
            "the panel keeps its colors"
        );
    });
}
