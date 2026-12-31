---
rs/greyscript-meta: minor
ts/greyscript-textmate: patch
rs/greyscript-intrinsics: minor
rs/greybel-interpreter: minor
rs/greybel-io: minor
rs/greybel-io-web: minor
ts/greybel-io-web: minor
duplex/io: minor
duplex/runtime: minor
duplex/greyhack: minor
rs/greybel-runtime: minor
rs/greybel-runtime-client: minor
rs/greybel-project: minor
ts/greybel-project: minor
rs/greyhack-message-hook-client: minor
dotnet/GreyHackMessageHook: minor
rs/greyhack-script-window: minor
rs/greyhack-script-window-web: minor
ts/greyhack-script-window-web: minor
rs/greyhack-text-mesh-assets: minor
rs/text-mesh-raster: minor
ts/wasm-host: minor
duplex/greyhack-test-support: patch
dotnet/GreyHackTestSupport: minor
ts/greybel-vs: minor
ts/greybel-editor-web: minor
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greyhack-script-window-page: minor
ts/greybel-api-reference-web: patch
---
# Script windows

- Programs can use Grey Hack 0.9.7442's script windows: `create_window` opens a window with labels, buttons, input fields, text areas, checkboxes, dropdowns, lists, progress bars, rows and columns, and `wait_event` and `poll_event` return the player's clicks, submits, changes and closing. Greybel draws the window as Grey Hack draws it in its default theme, and the player's typing, clicks, Tab, Enter and Space follow the game's rules.
- **Simulator:** `create_window` and the window, container and widget methods return, fail and pause as in the game, with its limits, error messages and pacing. A launched program's window closes when the program returns or crashes, and the run's window when the run ends. `add_dropdown` and `add_list` return "Invalid arguments" for an explicit `null` list, as in the game. While the window's changes wait for the game's 0.2 s spacing, the program's prints wait with them, as in Grey Hack. A `print` only queues its line, so `close` drops the changes made since the game last sent them, and a run or launched program that ends sends its last changes before its window closes, as in Grey Hack.
- **Editing:** the API reference, completion, hover and type checks know `create_window`, the `window`, `container` and `widget` types with their methods and limits, and the 22 functions such as `add_label(self, id)` and `wait_event(self)`; `typeof` tests on `"window"`, `"container"` and `"widget"` narrow to these types. `wait_event` and `poll_event` return a `windowEvent` map whose `type`, `id` and `values` keys come before the `map` methods of the same name, as at runtime, so `event.values.user` is the value of the `user` widget.
- **VS Code:** a program's window opens in its own tab once the program calls `show`, in simulated and in-game runs. The tab opens where the program's window was last, else in the output preview's column or beside the editor. Closing the tab sends `close` to the program at once; the tab closes with the window and when the run ends. A tab that opens behind another editor, such as the source of a breakpoint, shows the window when it comes to the front.
- **Web editor:** a program's window floats above the execute panel, one per run. Its title bar drags it and its close button sends `close`; it closes when the program closes it or the run ends.
- **Greybel MCP:** `run`, its `programs`, `run_tests` cases and `session_start` take `window_events`, which act in the window as a player (typing, clicks, changes, submits, closing) through the game's rules, timed from the program's start, its output, the window appearing or showing a text, or, in simulated runs, the program's n-th `wait_event` or `poll_event` read (`at_wait`). Results list each window with its widgets and values, the events the window sent and those the program took or dropped with the reason, and each action as performed, refused or never reached. Action times count from the program's start, and the result says when the `window_events_from` clock started. The result includes an image of the last window; `frames` with `windows: true` draws the window beside the terminal. `run_tests` cases check the window with `expected_window` and `expected_events` and save or compare its image with `window_screenshot_path` and `compare_window_image`, which gives the mean difference and saves the comparison with `compare_window_path`; `session_window_event` acts in a session's window and `session_window` shows it.
- **Command line:** `greybel execute` and `greybel repl` show the window as a page in the system browser (`--gui browser`, the default on a terminal): greybel serves it from 127.0.0.1 under a random token, prints its address and opens it, and the page sends the player's events to the program. `--gui off` prints the window's widgets, values and events to stderr when it shows and closes. `--gui-events FILE` plays a list of events in MCP's `window_events` format and reports each as performed, refused or never reached; `--window-screenshot FILE` saves the last window as a PNG.
- **In-game runs:** a program that Greybel runs in Grey Hack shows its window in VS Code, the command line and the MCP results, as a simulated run does, instead of on the game's desktop; the game takes the events by its own rules. The message hook closes a launched program's window when it returns, so its launcher can open a window again, and the run's window when the run ends or crashes. A run waiting in `wait_event` shows as waiting for input in the run monitor and the tray panel, and in-game profiles count `wait_event` as waiting. The hook still loads on Grey Hack versions without script windows.
- **Streaming Mode:** `run.streaming` in `greybel.json` lists the modes (`ip`, `url`, `email`, `bank`) whose addresses a simulated run's windows hide, as Grey Hack's Streaming Mode settings do; in-game runs follow the player's settings.
- **Guide:** the API reference guide's new chapter "Script windows" (`script-windows` in MCP `guide_read`) covers the widgets, events, `wait_event` versus `poll_event`, the limits and pacing, when a window closes and where Greybel shows it, with examples; the MCP skills point to it.
- **Faithful rendering:** the window's layout, colors, sprite shapes and fonts are measured from Grey Hack's own window and widgets, without shipping any game assets, and a game test compares Greybel's image of each window with the game's.
- **For developers:** the window core is the new crate `greyhack-script-window`, built for web pages as `greyhack-script-window-web` (`mount(element, { onEvent })`, then `apply(ops)`). The IO protocol 2.0 carries windows as `ApplyGuiOps`, `GuiEvent` and `GuiEventReport`; `greybel-io-web` has `PageGui` for TypeScript pages and `PageGuiServer` for Rust pages. The window event schedule (`WindowEventEntry`, `WindowSchedule`) lives in `greyhack-script-window`; `at_wait` uses the IO protocol's `ReadGuiEvents`, which a simulated run sends before each read of window events when `Launch.gui_reads` requests it.
