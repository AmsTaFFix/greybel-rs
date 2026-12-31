---
duplex/greyhack: minor
dotnet/GreyHackMessageHook: major
dotnet/GreyHackTestSupport: none
rs/greyhack-behaviour: patch
rs/greyhack-world-core: patch
rs/greyhack-world: patch
rs/greyhack-setup: minor
rs/greyhack-message-hook-client: minor
rs/greybel-runtime: minor
rs/greybel-builder: minor
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greybel-runtime: minor
ts/greybel-builder: minor
ts/greybel-vs: minor
duplex/runtime: minor
duplex/builder: minor
dotnet/GreyHackMessageHookProxy: major
rs/greybel-bundler: major
schema/greyhack-setup: patch
schema/doctor: patch
duplex/doctor: patch
rs/greybel-doctor: minor
rs/greyhack-setup-wizard: minor
---

- A program that fails in the game reports Grey Hack's error with its original file and line (greyhack 2.0 `ContextErrorRpc`) instead of "The program failed in Grey Hack.".
- On Apple Silicon with BepInEx 5, `greybel game status` and `greybel doctor` recommend the Steam launch option `/usr/bin/arch -arm64 /bin/sh "<game folder>/run_bepinex.sh" %command%`, so the game runs natively instead of under Rosetta.
- In-game runs send `keys` and session keys with greyhack 2.0 `TerminalKeysRpc`, which the hook responds to with `TerminalKeyCaptureRpc`: a terminal that captures keys after `greybel.init` gets every press and every key down, so several keys can be down at once, as in the simulator; any other terminal gets them as Grey Hack's terminal sends a player's to `poll_input`: the key name while a key is down, repeated every 250 ms, then `""`. The runtime checks its keys every 20 ms however often the program prints or draws, also with `performance`.
- Builds and imports into the game have no 120 s limit (they stop when the game exits or freezes) and VS Code shows a Cancel button; how they write files is described under the deploy script.
- Greybel warns when the message hook has another version than it implements (runtime 1.1 and builder 2.0 `HookVersionNotice`).
- The message hook mirrors each program terminal live and captures screenshots and an image of each game frame that drew output with the player's theme (greyhack 2.0 and runtime 1.1); MCP and CLI use these images by default and report simulator fallbacks.
- In-game profiling reports function and optional line timings (`profile_lines`) at their source locations, with time in `wait` and `user_input` (and the terminal-extension requests it carries) as waiting.
- For terminal images, the message hook stores only the output after the last `clear_screen` of a windowless program.
- Normal in-game sessions can pause, evaluate variables while paused and resume without starting in debug mode.
- A program run in the game ends when the Greybel connection that started it closes, also when the runtime, the MCP server or a daemon task exits without stopping it. The message hook stops it as a stop request would, so a run paused at a breakpoint or a `repl` session no longer stays in the game.
- Stopping an in-game run, such as ending a `repl` session after `exit`, returns at once when the program finishes while the stop arrives: the message hook reports one end, as a disposal, and Greybel also accepts the program's completion as the end of a stop.
- Installer scripts write line breaks in file contents as `char(10)` and `char(13)` instead of literal line breaks, which Grey Hack no longer accepts inside strings ("missing closing quote"); an installer is now a single line.
- In-world builds, including expanded `import_code` sources and programs launched in the simulated world, reject line breaks inside string literals with Grey Hack's lexer message and line number. Project builds still accept the Greybel extension and transpile the breaks to `char(10)`.
- A `debugger` statement stops in the game on its own line, as in the simulator, instead of on the next statement; a final `debugger`, as in-game `repl` sessions append, stops and evaluates code until the program continues, so in-game `repl` sessions retain their variables between evaluations. Evaluating code at a `debugger` statement doesn't stop the program a second time.
- A program that ends at once still gets a game screenshot: greyhack 2.0 `CreateContextRpc` takes `capture_width`, `capture_height` and `capture_frames`, so the hook draws from the first output.
- The message hook rejects requests unsupported by the current game mode with `RequestRefusalRpc` and a reason. Builds and imports work in multiplayer, while program execution and terminal captures require single-player.
- Running a program in Grey Hack while the player is in a multiplayer game fails with a clear reason (in-game runs need single-player; building and importing work online) instead of the misleading "no active single-player game".
- At the end of each game frame in which a Greybel program's terminal received output, the message hook sends one report after that frame's prints (greyhack 2.0 `TerminalFrameRpc`): the time its off-screen copy of Grey Hack's terminal took to lay out the frame's text, the terminal extension's time, command characters and `Show` commands, and the frame's image when frame images are on. The runtime ends each terminal update with this report (io 2.0 `TerminalUpdate.game_frame`).
- After each frame image, the message hook skips images for four times its drawing time, so images slow the game by at most a quarter, and reports each image's drawing time (greyhack 2.0 `TerminalFrameRpc.capture_microseconds`, io 2.0 `GameFrame.capture_microseconds`).
- After `greybel.init`, snapshots report key presses, active keys, command failures and truncated output through the program's input. `Hello`, `Size`, `TextSize` and `Commit` use hidden `user_input` prompts that the hook responds to within one frame.
- The player terminal's scene region has a 16-pixel collapse bar. Collapsing gives its space to text without changing `term.size`, `term.text_size`, mirror images or snapshots; a red dot marks frames shown while collapsed until expansion shows the latest frame.
- The message hook's `Features` config entry lists enabled Greybel features and defaults to `terminal-extension`. Without it, programs see vanilla terminal behavior and `greybel.init` returns 0. `greybel game configure --features <LIST>`, the setup wizard's terminal-extension switch and VS Code's setup view change the list, and `greybel game status` reports it. The setup status, the doctor's fix and the editors' setup use typed `Feature` names and omit names the hook doesn't know. `greybel game configure --features` without a value enables no feature. The MCP `game` tool's `set_features` takes `features` as a list, such as `["terminal-extension"]`, or `[]` for none.
- An in-game run's `features` reach the hook through greyhack 2.0 `CreateContextRpc.has_terminal_extension`: without `terminal-extension` the program's terminal is vanilla, as in the simulator, so `greybel.init` shows its prompt and returns 0 and command lines print as text.
- On macOS the message hook records how long other windows covered the game's entire window during an in-game run and reports it with the run's end (greyhack 2.0 `ContextCompletionRpc.covered_microseconds`, `ContextDisposalRpc.covered_microseconds`); it doesn't change how the game renders. The runtime passes it on as runtime 1.1 `GameWindowCover` and waits for the hook's `ContextDisposalRpc` when it stops a run.
- An in-game run whose connection to the message hook ends names why, such as a timeout or a lost connection.
