# Terminal extension

Greybel's terminal extension adds features to Grey Hack's terminal: scenes that the terminal draws itself (2D scenes, levels and 3D spaces), control of the terminal window and its printed lines, transactions and image uploads, and input that reports every key down. A program uses them through the modules `greybel:util`, `greybel:terminal` and `greybel:scene`, described in [Greybel libraries](#guide-greybel-libraries). This chapter covers where the extension works, how to turn it on and off, and what to plan for when a player doesn't have it.

## Where it works

- **Greybel's simulator:** `greybel execute`, runs and debugging in VS Code with its output preview, the web editor and Greybel MCP's `run`. VS Code's terminal and the CLI's terminal report no key releases, so there Greybel derives the keys down from the keyboard's repeat (see Keys from an editor terminal below).
- **Grey Hack with Greybel's message hook:** the hook is a BepInEx plugin in the player's own game. It provides the extension to every program that player runs, in single-player and in multiplayer, whether Greybel started the program or the player did.

A vanilla Grey Hack has no extension, and neither has a player who runs your program without the hook: a build copies the modules into the program, so it runs anywhere, but only a terminal with the extension draws scenes or reports active keys. Plan for those players (see Players without the extension below).

## Setup

The message hook needs BepInEx. With the `greybel` CLI:

```sh
greybel doctor
greybel doctor --fix
```

`greybel doctor` checks Greybel and the game's setup, and `--fix` installs BepInEx 5 and the hook of the release that matches your `greybel`, and enables the extension. When the doctor updates `greybel`, it installs the new release's hook as well, as an older hook may not run programs that a newer Greybel built (see Players without the extension below). The doctor also names, on macOS and Linux, the Steam launch option that starts the game with BepInEx. `greybel game` makes other choices, such as `greybel game bepinex install --bepinex 6`. In VS Code, the Overview's **Health** pane shows the same checks and fixes, and **Greybel: Set up Grey Hack** sets up the game on a page. Start the game with BepInEx; the extension is on from the start, with no command needed in the game. See [Tools](#guide-tools-game-connection) for the game connection.

## Turning it on and off

The extension is on by default everywhere. Turning it off gives a vanilla Grey Hack terminal, the one a player without the hook has, so a program's fallback can be tested:

- `run.features` in `greybel.json` lists the features of simulated runs, `["terminal-extension"]` by default; `[]` turns the extension off.
- VS Code's setting `greybel.features` and the `features` of a launch configuration, with `greybel.json` as the default.
- `greybel execute --features` with no value turns it off for one run.
- Greybel MCP's `run`, `run_tests` and `session_start` take `features`, and a `run_tests` case can set its own, so one test suite covers both terminals.
- The web editor's execute panel has a features toggle.
- In Grey Hack, the hook's `Features` setting in `BepInEx/config/GreyHackMessageHook.cfg` lists the enabled features, `terminal-extension` by default. `greybel game configure --features ""` turns it off and `--features terminal-extension` on again; VS Code's setup page changes it too. A run that Greybel starts in the game also follows that run's `features`.

```json
{
  "run": { "features": [] }
}
```

## Players without the extension

[greybel.init](#GREYBEL:UTIL_INIT) returns 1 with the extension and 0 without it. Without it, Grey Hack shows "Press any key to continue" and `init` returns once the player presses a key, so call it once at start, before anything else requests input. Call no scene or terminal function after it returned 0: their commands would show as text.

Give a program that should run for every player a second renderer, such as rich text printed with one replacing print per frame (see [GreyScript programs](#guide-greyscript-terminal-output)), and select it once from the result of `init`, as the [Availability](#guide-greybel-libraries-availability) section of the libraries chapter shows. Separate the game state and rules from the drawing, so both renderers share them. Input differs too: without the extension, `poll_input` returns only the last key pressed since the previous read, and no key releases. A program that needs the extension can exit with a message instead.

A program built with a newer Greybel than the player's hook can need a newer hook. Then it runs as without the extension: `greybel.init` returns 0. Players update the hook with `greybel doctor --fix install-hook`. A newer hook runs programs that an older Greybel built.

## Input and timing

In Grey Hack, key changes reach the program up to about 350 ms late. Read taps that must not be missed, such as a jump, from [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY), and active keys, such as walking, from [greybel.active_keys](#GREYBEL:UTIL_ACTIVE_KEYS), and move smoothly between reads: a tap shorter than the delay may never show in `active_keys`, and a player stops up to that long after letting go. `term.state` is as late. A press's `age` in `key_history` counts only up to the snapshot that carried it; the snapshot reaches the program up to about 250 ms later.

Functions that wait for the terminal, such as `greybel.init` and [Transaction.commit](#TRANSACTION_COMMIT), return within one game frame, about 8 ms at 120 frames per second; `term.size` right after a window change waits until the window's animation ends.

A program that doesn't read keys or sizes can turn off those reports with [snapshot sections](#guide-greybel-libraries-input-and-state).

### Keys from an editor terminal

VS Code's terminal and the CLI's terminal send a character for each key press and for each of the keyboard's repeats, but no key-up events. For runs from them, in the simulator and in Grey Hack, Greybel counts a key as down from its first character until its repeats stop: the key release delay after its last character while it hasn't repeated, else 0.25 s after its last repeat. The delay is `run.keyReleaseDelay` in `greybel.json` or the VS Code setting `greybel.interpreter.keyReleaseDelay`, 300 ms by default, or `--key-release-delay` of `greybel execute` and `greybel repl`; when it exceeds the keyboard's delay before a key repeats plus up to 0.25 s, [greybel.active_keys](#GREYBEL:UTIL_ACTIVE_KEYS) and [greybel.is_key_active](#GREYBEL:UTIL_IS_KEY_ACTIVE) report a key that stays down. `poll_input`, with and without the extension, follows only the characters: it returns a tap once, and a key that stays down again while its repeats arrive, up to 0.25 s after the last one. This has limits that Grey Hack's own terminal and the web editor don't have:

- A tap counts as down for the key release delay from when Greybel receives it, and a key that repeated counts as down for up to 0.25 s after its release, plus up to 0.25 s until the next snapshot.
- A key that stays down is down without a break from its first repeat on. Before it, a key release delay below the keyboard's repeat delay plus up to 0.25 s and a frame of the program releases the key until its first repeat reaches the program.
- The keyboard repeats only the key pressed last. A key that repeated stays down for the key release delay after another key's press, such as a jump while walking, and is then released even when it stays down; press it again to continue.
- Changing direction, such as from Right to Left, reports both keys down for up to the key release delay.
- A key that doesn't repeat counts as down for the key release delay only. On macOS, VS Code shows the accent menu instead of repeating letters such as A and S; see the VS Code guide.

Every character is also a press in [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY), so a key that stays down repeats its press, as in a text field. `poll_input` reads the queued presses of a key whose repeats arrive as one.

## Performance

A scene costs little script work per frame: the terminal stores its objects, the program changes only what moves, such as one sprite's `move`, and [show](#SCENE_SHOW) draws the frame. A rich-text frame costs much more: the entire screen is built as text in GreyScript and printed every frame, and Grey Hack lays out all of that text at each update. Drawing pixels into images in GreyScript, such as a raycaster's columns, costs script work per pixel; the image methods `blit`, `columns` and `spans` do that work in the terminal.

Measure in the game: Greybel MCP's `run` with `in_game: true` and `performance: true` reports the game frames, the functions by time and the time spent drawing. Profiling makes the program's work about 30–40% slower without slowing Grey Hack's frames, so compare the program's times between runs made with the same options. Frame images (`frames`) lengthen each game frame Grey Hack draws one in (about 10 ms in a 1000 × 600 window, 25 ms maximised); measure frame rates without them. A simulated run only estimates Grey Hack's time (see [Performance estimates](#guide-greyscript-performance-estimates)); treat it as rough.

## Covered windows on macOS

On macOS, while other windows cover Grey Hack's entire window, the game can run at about one frame per second. Frames, requests and screenshots slow down with it, so a request can take up to a second. In-game run results from Greybel say how long the window was covered; ensure it remains at least partly visible while timing a program.

## Limits

A terminal's images and scene share a memory budget, a scene has at most 4,096 objects and 20,000 triangles, and scenes and images have at most 1,024 pixels per side. Commands count toward Grey Hack's 160,000 characters per terminal update like any printed text. The [Limits](#guide-greybel-libraries-limits) section of the libraries chapter lists them all.

Grey Hack delivers printed lines in order, but its `clear_screen` discards the output not sent yet, command lines included. The library numbers each command line it prints, and its `clear_screen` waits for its own lines first; a line printed with `@print` right before a built-in `clear_screen` can still be discarded. The terminal counts the lines that never arrived in `term.state.missing_line_count`, and Greybel MCP's `run` result names them.
