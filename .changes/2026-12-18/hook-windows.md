---
duplex/greyhack: minor
duplex/greyhack-test-support: patch
dotnet/GreyHackMessageHook: major
dotnet/GreyHackMessageHookProxy: major
dotnet/GreyHackTestSupport: minor
rs/greybel-deploy: minor
rs/greybel-builder: minor
rs/greybel-runtime: minor
rs/greyhack-message-hook-client: major
schema/deploy: patch
---

- The message hook adds Greybel's icon to the tray of Grey Hack's top bar, with a badge and a panel that drops below it as the network panel does: the hook's version, the game's version and mode, the protocol, the listen address, the connections and the enabled features, then the ongoing deploys (project and progress) and runs (program, state and time), updated while it is open. A click on a run opens its run monitor, on a deploy brings its installer to the front. Its windows are the hook's own, drawn on the player's client: the game's server and other players never see them.
- Greybel's windows and panel use Grey Hack's window frames, controls, panel rows and theme colors, and the windows open and close with the game's window animations. Applying another game theme also recolors them.
- Builds, imports and asset syncs open an installer window with the project's name as title, a bar for each step (asset check, deletions, writes, compilations, finish) with its count or outcome, and Cancel; it closes at the end of a deploy without failure and stays on a failure or a cancel until the player closes it. The code editor and the terminal that run the deploy script are hidden and do not take the focus from the player's windows.
- Choosing an in-game run in the panel opens its run monitor (single-player): running, waiting for input, paused at a line or ended, the time since the start, and a read-only view of the program's terminal with its scene region, drawn as frame captures draw it. Stop ends the run as Greybel's stop does, and Greybel sees `ContextDisposalRpc`; the monitor collapses to its title bar.
- The deploy script's session starts its writes with a `Plan` command (schemas/deploy 1.0), which the script prints as a `Plan { write_count, compile_count }` progress line before the first `Write`: the count of files the deploy writes, assets included, and of the programs it compiles. The builder takes the total of its `Write` progress from it. The asset check prints `Comparison { compare_count, asset_count }` at its start and after each tenth of the assets.
- greyhack protocol 2.0: `DeploySessionRpc` takes an optional `title`, which the installer window shows. The builder sends the project folder's name, or the entry's file name without a project; imports send their root folder's name and in-game runs their project's or entry's.
- greyhack-test-support: `QueryHookRpc`, `OpenHookPanelRpc`, `PressHookPanelEntryRpc`, `PressHookButtonRpc` and `CaptureDesktopRpc` read and press the tray icon, its panel and jobs and the hook's windows (with their scale, opacity and closing state), and capture the screen, the tray or one window after a delay (`Reply.HookState`); `ApplyThemeRpc` applies one of the game's built-in themes without saving it, and the next player setup restores the theme before. `CoverWindowRpc` makes the hook report the game's window covered, as macOS does while other windows hide it, until the connection ends; `HookStateReply.render_frame_interval` gives Unity's render interval.
