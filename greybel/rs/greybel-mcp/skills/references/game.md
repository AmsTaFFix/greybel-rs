# The real game

Greybel reaches a running Grey Hack through the message hook, a BepInEx plugin installed in the game. Running and debugging programs need single-player; builds and imports also work in multiplayer.

## Set up Greybel and the hook

1. `doctor` (always available, changes nothing) returns the report as JSON: each check's `id`, `area`, `state` (`ok`, `warning`, `problem`, `unknown`), `title` and `detail`, its `fix` and the `manual` step when there is none. It covers Greybel's programs and a newer release, the toolchain store, the daemon, BepInEx, the message hook, its features and port, and whether the hook responds. With `--allow-game`, the hook check connects to the port of this server's in-game runs, which `mcpGameText` names, and warns when the responding game doesn't match the inspected folder. `game` names the game folder when it isn't found through `GREY_HACK_PATH` or the Steam libraries.
2. With the user's approval, `doctor_fix` applies one of the report's fixes per call by its id, such as `install-bepinex`, then `install-hook`, and returns the new report. Apply `update-greybel` first when the report has it; the MCP server must then be restarted before the other fixes. Downloads are checked against pinned hashes, and changes to the game need it closed.
3. Tell the user each `manual` step: a command to copy for a blocked program, the Steam launch option macOS and Linux need, or restarting Grey Hack after an install. Then `doctor` again to confirm that `hook-connection` is `ok`.

For choices the fixes don't make, such as BepInEx 6, another port, disabling the terminal extension or removing BepInEx or the hook, `game` makes one change per call with `action`: `install_bepinex` (with `bepinex` 5, recommended, or 6), `install_hook`, `set_port` (with `port`; the hook's default is 7777), `set_features` (with `features`), `remove_bepinex`, `remove_hook` or `remove_duplicate_steam_api`.

Get the user's approval before installing or removing anything: it changes their installation and game folder. `doctor_fix` and `game` exist only on a server started with `greybel mcp --allow-game`; without it, guide the user through `greybel doctor --fix` in a terminal instead.

## Running and importing

In-game runs need the `run` toolset and in-game sessions the `session` toolset besides `--allow-game`: a server started with `greybel mcp --allow-game --tools all` (Toolsets in the Greybel MCP basics).

- `run` with `in_game: true` builds the program and runs it in the game's single-player terminal, with the same `params`, `input` and `keys` as a simulated run (keys reach the program as a player's keys would: after `greybel.init` several keys can be down at once in `greybel.active_keys`, as in a simulated run; without it `poll_input` gets the key's name while it is down, then `""`, one key at a time, so a key pressed while another is down releases it and the released key isn't pressed again; `at_poll` is for simulated runs only), and returns its ending and terminal text. The game must be running with a single-player save loaded.
- `window_width` and `window_height` (default 1000 × 600) set the in-game terminal's size: Grey Hack lays the program's output out at that size, `term.size` and `term.text_size` report it after `greybel.init`, and `report` and screenshots show it; `run_tests` takes them for every case or per case. To test at a player's window, pass a size from `doctor`'s `terminalAreaText`, which gives the text area of a new and of a maximised terminal window on the player's screen, such as 640 × 358 and 1793 × 993.
- On macOS, while other windows cover Grey Hack's entire window, the game can run at about one frame per second, which slows frame times, terminal-extension requests and screenshots. Have the user ensure the window remains visible for measurements; in-game `run`, `run_tests`, `benchmark` and ended sessions say how long the window was covered during the run.
- `run` with `breakpoints` and `session_start` take `in_game: true` as well: breakpoints, stepping and `repl` sessions then work in the game's own interpreter, and a session responds to the game's `user_input` prompts as they arrive.
- A program's script window (`create_window`) in an in-game run shows in the result as in a simulated run, not on the game's desktop; `window_events` act in it and the game takes the events by its own rules, so the result lists only the window's side of them. `at_wait` is refused in the game, which doesn't report its reads; time actions with `at_seconds`.
- `import_into_game` copies a file or folder unchanged into the game's file system under `ingame_directory` (default `/root/`). To put a built program into the game, `build` it with `output` first and import that folder: a build's output folder, recognised by its `.greybel-source-maps.json`, goes where the build placed it, whatever `ingame_directory` says, so its `import_code` paths, also those of `build.split` parts, resolve. The program files go into the in-game folder `build` names, where `get_shell.build` compiles the entry; installer scripts and assets go into the build folder. To choose the folder, pass `ingame_directory` to `build`.

Both need `--allow-game`. A result notes when the installed hook's version differs from the one this Greybel targets; `doctor_fix` with `install-hook` updates it.

## Updates

`doctor` reports a newer Greybel release as a `release` warning with the fix `update-greybel`. After `doctor_fix` applies it, the user restarts the MCP server; in a terminal, `greybel doctor --fix` updates Greybel and then applies the other fixes with the new version.
