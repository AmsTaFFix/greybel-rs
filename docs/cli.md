# Greybel CLI

`greybel` builds GreyScript, runs and debugs programs in a simulated Grey Hack world or in the game, imports files, and provides a REPL, web editor launcher, and MCP server.

See [VS Code](vscode.md) for editor features and [Grey Hack integration](greyhack-integration.md) for game setup. Local builds, mock execution, and the REPL do not need the game or plugin. Upgrading from 0.2.0? See [removed and renamed commands](upgrading.md#greybel-cli-020-to-100).

## Installation

On macOS or Linux, `curl -fsSL https://raw.githubusercontent.com/ayecue/greybel-rs/main/install.sh | sh` installs the newest release: it verifies the archive's SHA-256, puts `greybel` in `~/.local/bin` and installs the toolchain. Pass options after `sh -s --`: `--dir DIR`, `--version VERSION`, or `--target TARGET` (for example `x86_64-unknown-linux-musl`; detected by default, musl where glibc is older than 2.28). `sh install.sh --help` lists them and their environment variables.

Or download a platform archive from [GitHub Releases](https://github.com/ayecue/greybel-rs/releases), extract it, and put `greybel` on your `PATH`. The archive also contains `greybel-daemon`, `greybel-runtime`, `greybel-builder`, `greybel-doctor`, `greyhack-world-server`, `greyhack-game-watch`, and `greybel-lsp`.

On first use, `greybel` installs these programs into `greybel/toolchains/<version>` in the user's data folder (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_DATA_HOME` or `~/.local/share` elsewhere). `GREYBEL_TOOLCHAINS` selects another store. It copies matching programs beside `greybel` or downloads the release and verifies its SHA-256. VS Code uses the same store. Checkout builds use `dev/<branch>` and do not download it; see [Development](development.md#development-programs).

To install from a checkout with Rust, run from its root:

```sh
for package in greybel-cli greybel-daemon greybel-runtime-stdio greybel-builder-stdio greybel-doctor-stdio greyhack-world-server greyhack-game-watch-stdio greybel-lsp-stdio; do
  cargo install --path apps/rs/$package --locked
done
```

Use `greybel --help`, `greybel <command> --help`, or `greybel` without a subcommand to list commands and options.

### If macOS or Windows blocks the programs

Release programs are unsigned and not notarized.

- **macOS:** downloaded files carry `com.apple.quarantine`, so Gatekeeper can block `greybel` or programs it starts. Allow the program under System Settings › Privacy & Security, or remove the mark from the extracted folder with `xattr -dr com.apple.quarantine <folder>`.
- **Windows:** Defender can block or remove unsigned programs; check Protection history and reinstall a missing toolchain with `greybel doctor --fix install-toolchain`. Smart App Control can refuse unsigned programs. SmartScreen can prompt for downloaded programs started from Explorer; remove Mark-of-the-Web with `Get-ChildItem <folder> | Unblock-File` in PowerShell.

`greybel doctor` identifies marked programs and the removal command; it does not remove marks itself.

### Doctor

`greybel doctor` checks these areas without starting a daemon or modifying the game, and names each problem's fix or manual step:

- **Programs and toolchains:** no download mark blocks `greybel` or its programs, the toolchain store has every program of this version, and no newer release exists. Fixes: `update-greybel`, `install-toolchain`.
- **Data folder:** Greybel can write to its data, toolchain, daemon and world folders (`GREYBEL_TOOLCHAINS`, `GREYBEL_DAEMON_FOLDER`, `GREYBEL_WORLDS` override them). Less than about 1 GB free is a warning.
- **Daemon:** none runs, or the daemon on `--daemon-port` is this version and responds. A daemon that owns the port's run lock but doesn't accept connections or respond within 10 s is reported with its PID. Fixes: `update-daemon`, `stop-daemon`.
- **Grey Hack:** the game is found (`--game FOLDER`, else `GREY_HACK_PATH`, else the Steam libraries); BepInEx and this release's message hook are installed with the `terminal-extension` feature; on macOS there is no duplicate `libsteam_api.dylib`. Fixes: `install-bepinex` (BepInEx 5), `install-hook`, `remove-duplicate-steam-api`, `set-features`; they need the game closed.
- **Message hook:** the hook responds on its port with a compatible protocol.

`greybel doctor --fix` applies all reported fixes after one confirmation; `--fix ID` applies one and `--yes` skips confirmation. `update-greybel` installs the newest release and replaces `greybel`, then runs the new doctor for subsequent fixes. `update-daemon` refuses to interrupt active runs or builds unless you approve stopping them. `--json` prints the `DoctorReport` from `schemas/doctor`; fix progress goes to stderr.

Other commands check for a newer release at most once daily on a background thread. `mcp`, `doctor`, `world`, and `daemon` do not; `GREYBEL_NO_UPDATE_CHECK=1` disables the check.

### Grey Hack setup

`greybel game` installs or removes BepInEx and the message hook and configures its port and features. See [Grey Hack integration](greyhack-integration.md#set-up).

## Projects and profiles

All settings are optional. Greybel finds the nearest `greybel.json` from the named file's folder, or from the current folder when no file is named. Without a manifest, paths use the current folder.

`greybel init [FOLDER]` creates a manifest with detected entries and the default seed. `--entry FILE` can be repeated; otherwise Greybel selects `main.src`, `main.gs`, `main.ms`, or the folder's only GreyScript file. An existing file requires `--force` to replace it.

```json
{
  "entries": ["src/main.src"],
  "extensions": ["src", "gs", "ms"],
  "strictMode": false,
  "build": {
    "output": "build",
    "mode": "Uglify",
    "ingameDirectory": "/root/",
    "autoCompile": true,
    "installer": { "active": true, "maxChars": 160000 },
    "split": { "active": false, "maxChars": 160000 },
    "variables": { "files": [".env"], "values": { "DEBUG": "0" } }
  },
  "run": {
    "seed": "test",
    "params": [],
    "programName": "myprogram",
    "memoryLimit": 1024,
    "variables": { "values": { "DEBUG": "1" } }
  },
  "profiles": {
    "release": {
      "build": { "mode": "Uglify", "obfuscation": true }
    },
    "ingame": {
      "extends": "release",
      "build": { "ingameDirectory": "/home/user/" }
    }
  }
}
```

`entries` supplies build targets and the default execution target. `extensions` sets omitted import suffixes in lookup order (default `src`, `gs`, `ms`). `strictMode` rejects syntax Grey Hack does not accept. `exclude` excludes type-analysis paths but not build dependencies. Unknown fields, diagnostic codes, and syntax feature names are rejected.

Profiles override `build` and `run`. Objects merge by key; arrays and scalars replace inherited values. `extends` applies a parent profile first. Select one with `--profile NAME` or `GREYBEL_PROFILE`; explicit command options take precedence.

Grey Hack saves at most 160,000 characters per file. Installer and split limits therefore range from 1,000 to 160,000. `run.memoryLimit` is in MiB and applies to mock execution. `run.lineLimits` (`{ "textPerLine": 256, "tagsPerLine": null }`, or `--text-per-line` and `--tags-per-line`) cuts long printed lines as the greyhack-customizable-output mod does instead of as the game does. See [schemas/greybel/model.schema](../schemas/greybel/model.schema) for every field, bound, and default.

## Build and transform

```sh
greybel build src/main.src
greybel build "src/*.src" dist --uglify
greybel build --profile release
greybel build src/main.src --output-filename app.src
```

The first argument is a file or glob; quote globs so Greybel expands them. Without one, every configured entry is built. `--output-filename` (`build.outputName`) requires a single entry.

Output defaults to `build/` under the project folder. A positional output folder is a base: `greybel build src/main.src dist` writes `dist/build/` unless `build.output` overrides it. `--disable-build-folder` writes directly into the base folder. Normally the previous output folder is deleted, so use a dedicated folder; with `--disable-build-folder`, only recognized stale installers and bundle parts are removed.

The output includes `.greybel-source-maps.json`, used by MCP `source_position` and when importing a build into the game. The file itself is not imported.

Set `build.split.active` to split output at line breaks when it exceeds `build.split.maxChars`. An oversized `main.src` becomes `main.1.src`, `main.2.src`, and so on, with ordered `import_code` calls in `main.src`. Builds reject lines over the limit, expanded output over 4,000,000 characters, and oversized imports below entry level because Grey Hack expands only one import level.

`build.assets` copies text data files needed at runtime, each at most 160,000 characters. `files` and `exclude` are project-relative globs; `ingameFolder` defaults to `assets` below `build.ingameDirectory`. Builds and launches synchronize changed assets and remove only assets recorded for that project. Programs locate them with `#envar ASSET_FOLDER`:

```greyscript
map = get_shell.host_computer.File(#envar ASSET_FOLDER + "maps/e1m1.txt").get_content
```

Simulated runs start as a normal user who cannot read `/root`; use a folder such as `/home/test/assets` or `run.user: "Root"`.

`build.assets.bundle` (`{ "module": "src/assets.src" }`) joins the assets into a few files of at most 160,000 characters, so a deploy writes fewer files, and generates `module` (default `assets-bundle.src`) exporting `FILES`, `TABLE`, and `read(path)`. Programs then read an asset by its path relative to the asset folder, or get `null`:

```greyscript
#import assets from "assets.src"
map = assets.read("maps/e1m1.txt")
```

Builds refuse to overwrite a file at `module` that lacks Greybel's generated-file marker.

`build.pack` packs PNG images into upload files for `greybel.upload`:

```json
"pack": [
  { "files": ["art/walls/*.png"], "palette": "art/palette.txt", "output": "walls.pak",
    "module": "src/art/walls.src", "level": 9 }
]
```

Each entry numbers its images from 0 in sorted path order; the generated module maps them to free terminal image ids when the program loads it. `palette` lists `RRGGBB` or `RRGGBBAA` colors, the first being index 0; a pixel color missing from the palette is an error. `level` is the DEFLATE level, 0–9 (default 6). Images are 1–1024 pixels per side. The module exports `FILES`, `PALETTE`, `PACK`, and `IMAGES` (each PNG path's image); see the `greybel-libraries` guide chapter. `greybel pack [output] [--level N]` performs this step without a build.

There is no `greybel transform` subcommand. Builds transform files and resolve dependencies. Standalone transformation is available in the editor and through MCP `transform`.

### Output modes

| Mode | Selection | Output |
|---|---|---|
| `Default` | `build.mode: "Default"` | Source without comments or special formatting. |
| `Uglify` | `--uglify` / `-u` | Minified code with literal and namespace optimizations. |
| `Beautify` | `--beautify` / `-b` | Code formatted with `format`. |

Uglify supports `--obfuscation` / `-o`, `--disable-literals-optimization`, `--disable-namespaces-optimization`, and `--exclude-namespaces NAME...` to preserve selected names. Obfuscation draws the short names from an expanded, non-ASCII character set.

`build.multilineStrings` or `--multiline-strings concatenation|join` selects how builds write strings with line breaks, including files inserted with `#inject`. The default `Replace` writes a file about the size of the source; the other two can push a file with a long string past Grey Hack's 160,000 characters. Beautify supports `--beautify-keep-parentheses`, `--beautify-indentation tab|whitespace`, and `--beautify-indentation-spaces N`. Use `--strict-mode`, `--file-extensions EXT...`, and `--silent` for source and reporting controls.

## Source imports and directives

```greyscript
#include "lib/constants.src"
#include_once "lib/util.src"
#import math from "lib/math.src"
import_code("lib/runtime.src")
```

- `#include` inserts code at that location and shares the including file's scope. `#include type` reads only type declarations and emits no runtime code.
- `#include_once` adds a file's code to the main program once, however many files load it. Loaded from a module, it runs at program start and its top-level names are globals that every module and the entry share; otherwise it runs at its first `#include_once`. A build writes it into the entry's output. With two or more uses, each must be at the top level of its file; a single use works like `#include`.
- `#import name from` evaluates and caches a module, binding `name` to `module.exports`.
- `import_code` loads a file once, like `#include_once`, but builds write it as a separate in-game file, and it returns no exports. A file that a module loads runs at program start with global names; a nested `import_code` runs right before the file that loads it, so place it at the head of that file. Builds rewrite the paths for their in-game locations and write every `import_code` into the entry file.

`//include`, `//include_once`, and `//import` are Grey Hack's comment forms. Dependency cycles are errors, except through `#include type`, which runs no code. Relative paths start at the importing file; absolute `import_code` paths start at the project folder, or the entry's folder without a project. Standalone transforms do not load dependencies.

Other compile-time directives:

```greyscript
name = #envar NAME
text = #inject "data.txt"
print #line
print #filename

#if DEBUG
print "debug"
#else
print "release"
#endif
```

`#envar` produces a string or null. For `#if`, unset, empty, `0`, and `false` are false; other values are true. `#inject` inserts file contents as a string; `#line` and `#filename` identify the source location. Editors and MCP checks use project build values for these directives.

### Syntax extensions

Trailing commas in list and map literals work in both modes. Strict mode accepts compound assignments (`+=`, `-=`, `*=`, `/=`, `%=`, `^=`) only in MiniScript files, as MiniScript 1.6.2 does; Grey Hack's compiler rejects them. Outside strict mode, Greybel also supports:

- compound assignments;
- `/* ... */` block comments and the `debugger` statement;
- bitwise operators `|`, `&`, `<<`, `>>`, and `>>>` (`^` remains exponentiation);
- `for` and `while` loops with their body on the same line, and trailing commas in call arguments;
- multiline string literals and parameter defaults that aren't literals, which builds rewrite for Grey Hack;
- string templates, `let`/`const`, `enum`, spread and map shorthand, destructuring, loop indexes, short functions, `switch`, ternary expressions, `??` and optional chains, `assert`, `export` and named imports, classes, and types in code.

Enable `strictMode` or `--strict-mode` when Grey Hack must accept the source without a Greybel build. The [Syntax features guide](../greybel/ts/greybel-api-reference-web/guide/chapters/syntax-features.md) provides examples and generated output. Disable individual features in `greybel.json`, for example `"syntax": { "ternary": false, "classes": false }`; unlisted features remain enabled.

### Environment values

Builds read `build.variables`; runs and the REPL read `run.variables`. Both read `.env` in the project folder by default. Files contain `NAME=value` lines; blank lines and lines beginning with `#` are ignored, and missing configured files contribute nothing.

```json
{
  "build": { "variables": { "files": [".env"], "values": { "RENDERER": "scene" } } },
  "run": { "variables": { "values": { "RENDERER": "text" } } }
}
```

```sh
greybel build src/main.src --env-files .env.local --env-vars DEBUG=1 NAME=Ada
greybel execute src/main.src --env-vars DEBUG=1
```

Later sources override earlier ones: `variables.files`, `variables.values`, `--env-files`, then `--env-vars`. Names belong inside `values`. These are configured values, not arbitrary process environment variables; do not embed secrets in distributed source.

## Installers and in-game builds

Installer generation and auto-compilation are enabled by default. Builds write numbered `installer<N>.src` files as needed, split at `build.installer.maxChars`.

```sh
greybel build src/main.src --no-installer
greybel build src/main.src --installer --max-chars 160000 --no-auto-compile
greybel build src/main.src --create-ingame --ingame-directory /root/myapp/
```

`--auto-compile` compiles installed or deployed builds and deletes their sources; `--no-auto-compile` retains sources. `--allow-import` permits runtime `import_code`. `--no-installer` affects installer files, not deployment.

`--create-ingame` deploys through message-hook port 7777 unless `--port` overrides it, while still writing local output. See [Grey Hack integration](greyhack-integration.md).

## Execute and debug

```sh
greybel execute src/main.src
greybel execute src/main.src --seed demo --params alpha beta
greybel execute src/main.src --interactive
greybel execute src/main.src --debug --break src/main.src:12
greybel execute src/main.src --env-type in-game
greybel execute src/main.src --screenshot terminal.png --window-width 1000 --window-height 600
```

Without a file, the first project entry runs. `--params` / `-p` supplies `params`; `--interactive` / `-i` prompts for one whitespace-separated line instead. `--program-name` changes the default `myprogram` binary name.

`--screenshot FILE` saves the final terminal as PNG at 1000×600 pixels by default; width and height accept 100–4000. In-game runs request Grey Hack's rendering with the player's theme and report a simulator fallback if unavailable.

On a terminal, a `greybel:scene` scene shows as coloured half-block cells, two scene rows per character row, fitted to the terminal above or below the last printed lines according to its dock side. `--screenshot` and `--stream` draw it at full resolution.

![The Doom example in a terminal, drawn with coloured half-block cells](../apps/rs/greybel-cli/assets/execute.png)

`--stream [PORT]` serves the live terminal on 127.0.0.1, selecting a free port when omitted. Endpoints are `/`, `/stream.mjpeg`, `/stream.y4m` at 10 fps, and `/frame.png`. For example, `ffmpeg -i http://127.0.0.1:PORT/stream.y4m game.mp4` records it.

When more than 160,000 characters arrive between terminal updates, Grey Hack discards the oldest output; simulated runs report the discarded amount.

### Keys in the terminal

The terminal sends key presses and keyboard repeats but no key-up events. For `greybel.active_keys` and `greybel.is_key_active`, Greybel infers release after `run.keyReleaseDelay` milliseconds (default 300, or `--key-release-delay`) for a key without repeats, and 0.25 seconds after the last repeat. Increase the delay if a key must stay active until its first repeat. The terminal extension guide explains polling and keyboard limitations.

### Script windows

`create_window` windows follow `--gui`:

```sh
greybel execute src/login.src                       # --gui browser on a terminal
greybel execute src/login.src --gui off
greybel execute src/login.src --gui-events events.json --window-screenshot window.png
```

![The Doom example's options window on the page of `--gui browser`](../apps/rs/greybel-cli/assets/script-window.png)

- `--gui browser`, the default when stderr is a terminal, opens a token-protected page on 127.0.0.1 and sends player events to the program. `GREYBEL_NO_BROWSER=1` prints the URL without opening it.
- `--gui off`, the default otherwise, prints window state to stderr and takes no events.
- `--gui-events FILE` plays a JSON event list, in the format of MCP's `window_events`, and implies `--gui off`.
- `--window-screenshot FILE` saves the last script window as PNG.

```json
[
  { "set": { "user": "bob", "pass": "secret" }, "at_seconds": 0.2 },
  { "click": "ok", "at_seconds": 0.5 },
  { "change": "remember", "value": 1 },
  { "submit": "search", "value": "nmap", "at_wait": 3 },
  { "close": true, "window": 2 }
]
```

Each entry has one action:

- `set` types into input, password and textarea fields, without an event;
- `click` clicks a button;
- `change` sets a checkbox, dropdown (item index) or list, then sends `change`; a checkbox without `value` toggles;
- `submit` optionally types `value`, then submits;
- `close` closes the window.

`at_seconds` counts from the target window being shown; `window` selects the n-th window the program shows, the first by default. `at_wait: n` instead plays the event just before the program's n-th read of its window events (`wait_event`, or a `poll_event` its 100 ms limit lets through), in simulated runs only. As for a player, an action on a hidden, disabled, missing or wrong kind of widget is refused, and events go out at least 200 ms apart. At the end, stderr lists each event as performed or refused with its time, and those never performed with the reason.

In-game runs support the same display modes except `at_wait`. `greybel repl --gui browser|off` also displays script windows.

### Mock and shared worlds

The default `--env-type mock` generates a world from seed `test`; `--seed` / `-s` changes it. Programs run as user `test`; `--user root` or `run.user: "Root"` selects root. `get_shell("root", "test")` returns the local root shell. The simulation approximates Grey Hack; use an in-game run when exact behavior matters.

`execute`, `repl`, and `mcp` share the daemon's world server for each seed with other commands and VS Code windows. The daemon listens on 127.0.0.1 port 41741 and starts a runtime and world server when needed. An idle world server stops after 600 seconds by default.

| Option | Effect |
|---|---|
| `--daemon-port PORT` | Select another daemon; also `GREYBEL_DAEMON_PORT`. |
| `--daemon-idle-timeout SECONDS` | Set daemon idle timeout; 0 disables it. Also `GREYBEL_DAEMON_IDLE_TIMEOUT`. |
| `--daemon-auto-update` | Update an older daemon to the newest compatible release once no runs or builds use it; also `GREYBEL_DAEMON_AUTO_UPDATE`. |
| `--world-idle-timeout SECONDS` | Set world-server idle timeout; 0 disables it. |
| `--own-world` | Use a private in-memory world per program; also `GREYBEL_OWN_WORLD`. |
| `--world ADDRESS` | Use a specific world server. |
| `--worlds FOLDER` | Select saved-world storage; also `GREYBEL_WORLDS`. |

Worlds default to `greybel/worlds` in the user's data folder and are indexed in `worlds.json`. Compatible older saves are migrated. Saves with an unrecognized layout are renamed `.outdated` or `.unreadable` and regenerated; a save from a newer Greybel is not modified.

```sh
greybel world list [--json]
greybel world delete --seed old [--stop]
greybel world reset --seed test
greybel world locate --seed test
greyhack-world-server --seed test
```

Deleting a running world requires `--stop`, which interrupts its programs. `reset` also interrupts programs. See `greyhack-world-server --help` for standalone server options and [`schemas/world-list`](../schemas/world-list/model.schema) for JSON fields.

A run compiles the program into its user's home folder, normally `~/myprogram`, so `program_path` and `launch(program_path)` work. In-game binaries exist only for the run.

### In-game execution

`--env-type in-game` (alias `ingame`) uses message-hook port 7777 unless `--port` overrides it. Execution and debugging require single-player. On macOS, fully covering Grey Hack can reduce it to about one frame per second and slow terminal requests and screenshots; stderr reports covered time.

### Terminal debugger

`--debug` / `-d` stops at `debugger` statements and breakpoints. Each `--break FILE:LINE` adds a breakpoint and implies debug mode. At a stop, enter `help` for commands. Common commands are `continue`, `next`, `step`, `out`, `stack`, `vars`, and `terminate`; other input is evaluated in the current frame.

![A run stopped at a breakpoint, with its call stack, its variables and an evaluated expression](../apps/rs/greybel-cli/assets/debugger.png)

## Daemon and tasks

`greybel-daemon` listens on 127.0.0.1 port 41741 (`--port PORT`). Commands, MCP, and VS Code start it when needed. A user-only token in `greybel/daemon/<port>.token` authenticates local clients. `GREYBEL_DAEMON_FOLDER` overrides that folder.

The daemon starts toolchains as tasks, tracks their output and state, and ends a task when its controlling app disconnects unless detached. Tasks run in separate process groups or Windows job objects so stopping a task also stops its children. The daemon stops after 600 seconds without connections or running tasks; `--idle-timeout 0` disables this.

Start locks prevent duplicate daemons, and run locks identify the process owning each port. A daemon that owns the port but doesn't accept connections within 30 s, or doesn't respond within 10 s, is reported with its PID, for example *"greybel-daemon (PID n) on port p stopped responding"*. Stop it with `greybel doctor --fix stop-daemon`, then run the command again. `greybel-daemon start` performs the checked startup sequence and prints the PID.

A task selects its requested compatible installed toolchain or downloads and verifies the required release. `GREYBEL_TOOLCHAINS` or the daemon's `--toolchains FOLDER` selects the store. Versions unused for 30 days are removed except the newest release, the daemon's version, and versions with running tasks. Development `dev/<branch>` toolchains require an exact local installation.

```sh
greybel daemon tasks                 # --all includes the 50 most recent ended tasks
greybel daemon kill 3
greybel daemon stop
greybel daemon update                # --version V; --force stops active tasks
greybel daemon toolchain list
greybel daemon toolchain install 0.4.1
greybel daemon toolchain path 0.4.0 --requirement ^0.4
greybel daemon toolchain remove 0.4.1
```

These commands select the daemon with `--daemon-port PORT` or `GREYBEL_DAEMON_PORT`; the default port is 41741. `tasks`, `kill`, `stop` and `update` also accept `--port`.

A command connecting to an incompatible daemon reports both versions. `greybel daemon update` or doctor's `update-daemon` replaces it; active runs and builds require `--force` or confirmation. Updates stop world servers after saving their worlds.

## Import files without building

```sh
greybel import scripts
greybel import src/main.src --ingame-directory /root/myapp/ --port 7777
```

`greybel import TARGET` uploads a file or folder unchanged through the hook. The destination defaults to `build.ingameDirectory` (`/root/`); `--profile` applies and `--silent` suppresses completion output.

A folder containing `.greybel-source-maps.json` is imported to the locations recorded by its build, regardless of destination, so `import_code` paths resolve. The source-map index itself is omitted. See [Grey Hack integration](greyhack-integration.md) for setup.

## REPL

```sh
greybel repl
greybel repl --seed demo --profile development
```

The REPL evaluates code in one persistent mock program, retaining variables and functions and displaying script windows like `execute --gui`. Non-null expression results print. Incomplete blocks continue on following lines; an empty line submits multiline input. Relative imports resolve from the current directory, and project run and source settings apply.

![A REPL session that lists the files of a folder in the simulated world](../apps/rs/greybel-cli/assets/repl.png)

Enter `exit` or send end-of-input to quit. Evaluation errors do not discard the session. The standalone REPL supports only mock worlds.

## Web editor

```sh
greybel ui
greybel ui --url https://editor.greyscript.org
```

This opens the web editor in the system browser; it does not start a local server.

## MCP server

Start a **stdio** MCP server with:

```sh
greybel mcp
greybel mcp --tools all
```

`--tools SETS` selects the toolsets the server lists, comma separated or repeated; `GREYBEL_MCP_TOOLS` sets the same list. Without it, the server lists `code`, `build`, `world` and `setup`. `all` selects every set. An unknown name is an error that lists the valid ones.

| Set | Tools |
|---|---|
| `code` | `api_search`, `api_reference`, `guide_search`, `guide_read`, `check`, `quick_fixes`, `apply_fix`, `document_symbols`, `find_symbol`, `find_references`, `describe`, `call_hierarchy`, `rename`, `transform` |
| `build` | `build`, `pack`, `source_position` |
| `run` | `run`, `run_tests`, `benchmark` |
| `session` | `session_start`, `session_input`, `session_wait`, `session_pause`, `session_continue`, `session_step`, `session_evaluate`, `session_breakpoints`, `session_screen`, `session_window`, `session_window_event`, `session_list`, `session_end` |
| `world` | `world` |
| `setup` | `doctor` |

`--allow-game` adds `import_into_game`, `doctor_fix` and `game` independently of the selected toolsets. The server's instructions name the sets it omits and how to enable them, so an assistant can tell the user when a task needs them. `greybel mcp call` reaches every tool regardless of `--tools`.

**Small context windows.** A client sends every listed tool's schema to the model. Measured with `initialize` and `tools/list` over stdio, the default lists 19 tools in 18 KB of JSON, about 4,500 tokens; `--tools all` lists 35 tools in 82 KB, about 20,500 tokens, and `--tools all --allow-game` 38 tools in 85 KB, about 21,300 tokens. The `run` set alone takes about 8,600 tokens and `session` about 7,400. For a model with a 32k-token context, retain the default and run programs with `greybel mcp call run …` in a terminal, or add only `run`: `--tools code,build,world,setup,run` takes about 13,000 tokens.

Call a tool directly without an MCP client:

```sh
greybel mcp call run '{"code":"print(\"hi\")","screenshot":true}'
greybel mcp call run @arguments.json --image-folder screenshots
greybel mcp --daemon-port 41858 --worlds ./worlds call api_search '{"query":"print"}'
```

Arguments may be a JSON object, JSON file path, or `@FILE`. Direct calls print text results and exit nonzero for tool errors. `--image-folder FOLDER` saves decoded images instead of listing them.

Tools cover API and guide lookup, checks and fixes, transforms, builds, packing, benchmarks, runs and test cases, sessions, worlds, source positions, and code navigation. Tool schemas describe their arguments. Program tools accept `code`, `path`, or `project` with optional `entry`; without them, they use the current folder's project. `build` with a project and no entry builds every entry. Blank optional strings count as absent.

With the `run` set, `run` returns terminal text, optional layout/style reports, screenshots, frames, and performance data. It supports input, scheduled keys, breakpoints, watch expressions, and 2–8 concurrent programs in one simulated world. `run_tests` checks output and exit status per case.

The `session` set's tools, such as `session_start`, `session_input`, `session_wait`, `session_step`, `session_evaluate`, and `session_end`, control interactive runs. Sessions support run, debug, and REPL kinds, groups, and MCP elicitation through `prompt_user`. Up to 8 sessions run concurrently; a session without calls for 10 minutes ends. Sessions and runs using one seed share its world.

Navigation tools include `document_symbols`, `find_symbol`, `find_references`, `describe`, `call_hierarchy`, and `rename`. `rename` writes files unless `dry_run` is true. Relative paths use the server process's working directory.

`doctor` returns the same report as `greybel doctor --json` without changes. Game access is disabled by default. Enable in-game runs and sessions plus `import_into_game`, `doctor_fix`, and `game` only for a trusted client:

```sh
greybel mcp --allow-game --port 7777 --tools all
```

These tools can execute programs, import files, and change the game setup. In-game execution requires single-player and a compatible message hook.

### Skills

The server bundles six Agent Skills: `greyscript-coder`, `greyscript-reviewer`, `greyscript-qa`, `greyscript-architect`, `greyhack-assistant`, and `greyhack-qa`. Supporting clients expose them through `skills/list`; every client can read `skill://<name>/SKILL.md`.

Install them for folder-based agents:

```sh
greybel skill install            # .agents/skills in the current folder
greybel skill install --global   # ~/.agents/skills
greybel skill install --dir FOLDER
```

Reinstallation replaces Greybel-generated skill folders. Folders not generated by Greybel require `--force`.
