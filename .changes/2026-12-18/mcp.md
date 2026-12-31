---
rs/greybel-mcp: minor
rs/greybel-cli: minor
ts/greybel-api-reference-web: patch
rs/greybel-builder: minor
rs/greybel-bundler: major
rs/text-mesh-core: minor
rs/text-mesh-layout: minor
rs/text-mesh-raster: minor
rs/greyhack-terminal-text: minor
rs/greyhack-terminal-video: minor
rs/greyhack-terminal-web: major
rs/greybel-io: minor
rs/greyscript-intrinsics: patch
rs/greybel-runtime-web: none
rs/greybel-runtime-stdio: none
rs/text-mesh-webgl: none
rs/greyhack-setup: patch
duplex/io: minor
rs/greybel-io-web: minor
ts/greybel-io-web: minor
ts/greybel-runtime-web: patch
ts/greybel-editor-web: patch
ts/greybel-vs: patch
rs/greyscript-meta: patch
rs/greybel-core: patch
rs/greybel-interpreter: minor
rs/greybel-runtime: minor
rs/greybel-runtime-client: minor
rs/greybel-daemon-client: patch
rs/greybel-daemon-server: patch
rs/greybel-type-analyzer: minor
ts/greybel-runtime: minor
duplex/runtime: minor
rs/greybel-io-terminal: patch
---

`greybel mcp` adds tools for building, checking, running, debugging and testing programs in the simulator and in Grey Hack:

- **Runs:** `run` supports multiple programs, conditional breakpoints, watches and scheduled keys. It reports breakpoint resolution, function-named stack frames, the world's identity and times from the program's start.
- **Sessions:** `session_start`, `session_input`, `session_wait`, `session_screen`, `session_pause`, `session_continue`, `session_step` and `session_end` run, debug and REPL programs interactively, alone, as a group of a project's entries or in Grey Hack. A `session_input` key goes before scheduled keys that are due later, and one sent before the `keys_from` start is pressed when it comes. `session_pause` and `session_continue` also pause normal runs (runtime 1.1 `Launch.pausable`), without compiling debug statements. `session_start` with `stream`, and `greybel execute --stream [PORT]`, stream the terminal over HTTP on 127.0.0.1 as Motion JPEG and YUV4MPEG2 (new `greyhack-terminal-video`).
- **Keys:** `keys` schedules overlapping key presses at times or at `poll_input` calls, and results list each key press by the text `poll_input` returns, with the keyboard-reading polls that returned it in simulated runs and the times it was sent in Grey Hack; a key pressed again in the next poll is a new entry. Simulated runs report the keys down through `greybel.active_keys`, an `at_poll` key from its first poll through its last. After `greybel.init` keys overlap in Grey Hack as in the simulator. The listing names exactly what the program could read: without `greybel.init` the key `poll_input` returns, after it every key pressed or down. Without `greybel.init` a key that goes down releases the key that is down, which isn't pressed again, as in Grey Hack's terminal, and the result names the keys `poll_input` stopped returning early. `at_seconds` and `until_seconds` count from `keys_from`, while the listed key times count from the program's start, as frame times do, and the listing says when the `keys_from` output came.
- **Terminal text:** `run`, sessions and `run_tests` take `terminal: "auto"` (default), `"full"`, `"text"` or `"none"`; `auto` shows only readable lines when more than 8 have no letters or digits after removing rich-text tags and cut fragments, or consist mostly of tag text, and both `auto` and `text` omit the remnants of terminal-extension command lines Grey Hack cut. `text_path` saves the printed lines with their tags.
- **Features:** `run`, `session_start` and `run_tests` take `features` (default all) selecting the Greybel features a simulated run enables (runtime 1.1 `Launch.features`, the `Feature` enum); `greybel.json` `run.features` is the default. Without `terminal-extension` the terminal is vanilla Grey Hack, for testing a program's fallback. A `run_tests` case's own `features` overrides the call's, so one suite covers both. `greybel execute --features terminal-extension` (or an empty `--features`) sets the same list.
- **Reports:** `report` (`"summary"`, `"styles"`, `"geometry"`, `"lines"`) describes the terminal's layout: rows, glyphs past the window or over other lines, gaps below short lines, line heights and offsets, and each line's visible and tag characters against Grey Hack's 256 and 2,048 limits. `ignore_overlaps` and `ignore_overlap_glyphs` omit intentional overlaps. A line's drawn height includes its `<mark>` backgrounds, so rows of half blocks with a marked lower half get no gap hint.
- **Images:** `screenshot` and `screenshot_path` draw the terminal with Grey Hack's fonts; `region`, `scale`, `window_width` and `window_height` shape it. `compare_image` compares the screenshot with a reference picture and gives their mean difference, and `frames` selects and saves frames or a contact sheet. In-game screenshots, frames and streams use images drawn by Grey Hack (greyhack 2.0 `TerminalFrameRpc`, io 2.0 `TerminalUpdate.game_frame`); without a graphics device the simulator draws them, and the result says why.
- **Performance:** `performance` reports frames, their intervals and characters against Grey Hack's 160,000 per update, the widest and most tagged printed lines, and functions by self time (`function_limit`; `per_frame` for the time after the first frame). `line_profile` adds source lines by self time, in simulated and in-game runs. Simulated runs report interpreter work per frame without waits (io 2.0 `TerminalUpdate.work_microseconds`) with an estimate for Grey Hack per workload; in-game runs report the work Grey Hack measured per game frame, text layout time and scene `show` commands (greyhack 2.0 `ContextWorkRpc`, `TerminalFrameRpc`). `frame_work` lists each frame's work, `repeat` (2 to 10) gives the median and range across runs, and a warning names replacement frames that Grey Hack can show half drawn. The interpreter's `InterpreterOptions.profile` is a `ProfileFlags` bit set (`FUNCTIONS`, `LINES`) and runtime 1.1's `Launch.profile` takes the same bits.
- **Benchmarks:** the `benchmark` tool times a snippet: `setup` once, then `body` in a loop and an empty loop, reporting the time per iteration and the Grey Hack estimate, or the measured time with `in_game`. In-game `run`, `benchmark` and `run_tests` calls take turns, and a call that waited says so. A failed benchmark names its lines, also in the terminal's error line, as `` `body` line 2 ``.
- **Tests:** `run_tests` runs cases inline or from `cases_path`, in the simulator or one after another in Grey Hack. Each case can set `path` (relative to the cases file), `params`, `input`, `keys`, `keys_from`, `timeout_seconds` and `terminal`, check `expected_output`, `contains`, `excludes`, `numbers` (a number after a text within a range) and `expected_exit` (`any` passes completion or a runtime error, not a timeout), and save and compare a screenshot (`screenshot_path`, `compare_image`, `compare_path`). Failing cases show the end of their terminal and, as `run` does, the keys the program read; `terminal_on_pass` shows the terminal for passing cases too.
- **Building:** `build` takes `split` to override `build.split`, lists every output file's characters against 160,000, names the in-game folder `import_code` uses, sums up assets and installer scripts (all of them with `list_files`), and writes builds over 20,000 characters to a temporary folder. `build` and `transform` take `mode` as `greybel.json` spells it.
- **Checking and code tools:** code tools follow project imports and build values and cover Greybel's library modules. `api_reference` suggests close names, and `api_search` and `guide_search` rank their results.
- **World and setup:** `world` inspects networks and computers, lists files below a `path`, and lists or deletes saved worlds (`action: "list" | "delete"`; a running world only with `stop: true`). `doctor` reports the checks of `greybel doctor`, among them a newer release, Grey Hack's setup and whether the hook responds on the port in-game runs use, and the running game's terminal sizes; `doctor_fix` applies one of its fixes and `game` changes the setup, also its features (`--allow-game`).
- **Tool conventions:** without `code`, `path` or `project`, tools use the project of the `greybel.json` in the current folder, and `run`, `run_tests` and `session_start` name the entry that ran; `project` and `entry` select a project's program; empty optional text counts as absent; arguments a tool doesn't declare fail, also inside cases, `programs` and key presses, naming the case and saying when a field belongs at the top level (schemas allow additional object fields so clients forward such fields); schemas list enum values inline; a missing file is named by its full path. When the message hook stops responding, results say when it last responded.
- **Skills and CLI:** six Agent Skills come through the MCP Skills extension and `skill://` resources and install with `greybel skill install`. `greybel mcp call TOOL [JSON|@FILE]` calls a tool without an MCP client, and `greybel execute --screenshot FILE` saves the terminal image.
- **Guide:** the guide documents rich-text tags as Grey Hack draws them (`<scale>`, `<indent>`, `<pos>`, `<voffset>`, `<mark>` height and extent, `<line-height>` overlays), the terminal's line spacing and 24 px minimum line height, terminal sizes, key repetition for `poll_input` and any-key `user_input`, how replacing prints share an update, fractional indexes, `range` counting down, loop costs measured in Grey Hack, and every `build` setting of `greybel.json` with its default.

Elsewhere:

- `poll_input` receives keys in the web editor and VS Code (io 2.0 `PollKey`); in the CLI terminal it returns the latest key pressed since the previous poll.
- Simulated runs report output beyond Grey Hack's 160,000 characters per update.
- The `list.pop` and `list.pull` descriptions say "If the `list` is empty".
- A shorthand `if` followed by `else if` (`if a then b else if c then d`), which Grey Hack rejects, reports `a shorthand 'if' can't continue with 'else if'` with a hint to write a block.
- The type analyzer warns when a map with dynamic keys calls an unknown method.
- Auto-compile resource folders have stable names derived from the project across repeated builds.
- Large relayed messages arrive complete, also in a batch that contains complete frames. Runtime connection failures include the process exit, the runtime log or the end of the daemon log.
- A program's last large output arrives before its exit or stop.
- A failed `run` with a screenshot or `compare_image` says that its images show the terminal when the program failed (`TerminalInspection::describe_failure_images`).
- Breakpoint results separate statements that were never reached from conditions that were never true, with reach and condition counts. The runtime sends these counts in the runtime protocol 1.1 message `BreakpointReport`.
- `performance` notes a program that draws more than two scene frames or replacing prints per terminal update, in simulated runs and in-game, with the frames it drew against the updates the run measured, since the terminal shows only the last frame of each update.
- With `--allow-game` and a responding single-player game, simulated `run` with `performance` and `benchmark` give their Grey Hack estimate as one line with the range and a pointer to `in_game: true`. A program that shows a `greybel:scene` scene is estimated with the slowdown measured on scene programs alone (8–25×: sprites, turning meshes and levels), marked as a rough range because the simulator's time varies about 2× with the processor core it runs on.
- In-game `performance` results, the `run` tool description and the running skill state that profiling makes the program's work about 30–40% slower in Grey Hack (45–50% with `line_profile` too), while Grey Hack's game frames are not slowed: `frames` alone enables frame images.
- In-game `frames` results state how many game frames Grey Hack drew an image of and the median and longest time each took on its main thread, which lengthens that game frame.
- `run_tests` takes `window_width` and `window_height` per call or per case, as `run` does.
- In-game results show the terminal text the program printed, without the failures of the MCP's model of the game's terminal, which `commands: true` lists separately; that listing and the frames apply `ImageOffset` to the image ids, as the game does.
- In-game `run`, `run_tests`, `benchmark` and ended sessions, and `greybel execute --env-type in-game`, say how long Grey Hack's window was covered during the run, since macOS can then slow the game to about one frame per second, which affects frame times, request times and screenshots.
- In-game `run` and `run_tests` lay out the game's terminal at `window_width` × `window_height` (default 1000 × 600), so the program's `term.size`, `report` and screenshots agree.
- A differing `build.pack` module is noted once per module in a server session, across runs, sessions, program groups and test cases, until the module its files generate changes.
- A simulated run whose rich-text frames print at least 2,000 characters at median is estimated with the slowdown measured on rich-text frame programs (8–37×), names the class it applied and says that the range is rough, since the factor depends on what a frame does and on the processor core the simulator runs on.
- Simulated `performance` and `commands: true` count a `greybel.upload` as the characters of the compressed upload lines it printed, as Grey Hack does, not as the commands they carry.
- An in-game run's frames are the game frames in which Grey Hack drew output, each with the prints that arrived in it and its image, and `performance` says how many game frames showed several prints at once. When Grey Hack's screenshots cover only some frames, the result says how many it captured no screenshot of, with the longest time without one. `frames` by count or interval names the time before which frames are no longer retained, and an `at_seconds` time before them the oldest retained frame. In-game `frames` select the frame on screen at each time and end with the last frame, and a selected frame without an image is named or shown by Grey Hack's screenshot taken while it was still on screen.
- An in-game run that is stopped, such as at its timeout, takes its screenshot of the terminal before the stop; when Grey Hack captures no image, the simulator draws the screenshot and the result says why.
- `frames` with `changes` marks two Grey Hack images as flicker only when their frames printed the same text and showed the same scene frame, so scene animations aren't flicker.
- In-game `performance` uses each game frame's report for its scene-frame count, terminal-extension command times and text layout time, so these figures agree. Its program work is per game frame and says how many game frames had a work report of their own, and its note on scene frames that are never seen compares them with the game frames, once.

- **Upgrade:** `BuildOutput::find_oversized_file` is `OutputFile::size_violation`.
- The `pack` tool packs a project's `build.pack` images into upload files and rewrites their modules, with `level` overriding every entry's, and reports each entry's images, files and characters; `build` does the same before transpiling and lists the module it rewrote. `run` with `commands: true` lists terminal-extension transactions with their results.
- `run` accepts `code` with `project`: the snippet is a virtual `code.src` in an entry's folder and uses the project's imports, settings, assets and packs. `keys_from: "first_output"` ignores terminal-extension probes and requests, starts at a prompt the program waits at or at its first scene frame, and a run whose `keys_from` start never comes says that no key was sent. The request line of a vanilla `greybel.init` prompt doesn't appear in MCP terminal text.
