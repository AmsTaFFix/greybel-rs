# Greybel for VS Code

Greybel VS adds GreyScript editing, builds, imports, execution, and debugging for `.src`, `.gs`, and `.ms` files in desktop VS Code and compatible web editors.

See the [CLI guide](cli.md) for command-line use and [Grey Hack integration](greyhack-integration.md) for game setup. Upgrading from Greybel VS 3.1.0? See [Upgrading](upgrading.md#vs-code-extension-310-to-400).

## Install

1. Install **Greybel VS** from [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=ayecue.greybel-vs) or [Open VSX](https://open-vsx.org/extension/ayecue/greybel-vs). VS Code 1.90 or later is required.
2. Open a GreyScript project folder.
3. Open a `.src`, `.gs`, or `.ms` file to activate the extension.

One package supports desktop and web. The web extension uses WebAssembly workers. Desktop starts with the same workers and prompts to install its native `greybel` toolchain; **Greybel: Install Greybel's programs** runs installation later.

Native programs are stored in `greybel/toolchains/<version>` in the user's data folder, or under `GREYBEL_TOOLCHAINS`, after SHA-256 verification. The CLI and extension share this store. Desktop uses native `greybel-lsp` and daemon tasks for builds, runs, doctor checks, and setup; mock worlds are saved and shared with other windows and CLI commands. Development builds request `dev/<branch>` installed by `make install-toolchain` ([Development](development.md#development-programs)).

If native programs cannot run, desktop continues with WebAssembly workers and reports why. Grey Hack import, setup, and execution then become unavailable, and the mock world belongs to that window without persistent storage. See [blocked programs](cli.md#if-macos-or-windows-blocks-the-programs).

## Quick start

1. Create `main.src`:

   ```js
   print("Hello from Greybel")
   ```

2. Run **Greybel: Run file from context** from the Command Palette or editor context menu.
3. Enter program arguments when prompted, or submit an empty prompt.
4. Use **Greybel: Build file from context** to write output to `build/`.

Add [`greybel.json`](#project-configuration) to configure entries and shared settings.

## Features

- Syntax highlighting, completion, signatures, hover documentation, diagnostics, formatting, symbols, definitions, references, rename, and call hierarchy.
- Documentation-aware completion and rename for `@param` tags, type hover, deprecation strikes, and faded unused or unreachable code.
- Import-path hover and navigation, including a summary of the target file's top-level declarations.
- Document and workspace symbols for code and documented types, plus Go to Type Definition.
- Keyword and block snippets, map-key completion, comment-tag completion, and import-path completion.
- Color swatches and a picker for TextMesh color tags.
- Syntax-aware folding, selection expansion, and configurable inlay hints.
- Quick fixes for missing imports, misspellings, unused code, unreachable statements, and diagnostic suppression.
- Default, minified, and formatted transformations; project builds, installers, and optional game deployment.
- Simulated or in-game execution with breakpoints, stepping, variable editing, and paused evaluation.
- A pseudo-terminal, TextMesh Pro output preview, script windows, profiling, API reference, snippets, and sharing.

## Overview

The Greybel sidebar's **Overview** contains:

- **Project:** active project, entry and profile selection, entries to build, and actions for Run, Debug, Build, profiling, Import, Preview, Share, API reference, launch configurations, and Greybel's settings. Entry selections are workspace state, not manifest fields.
- **Jobs:** current work and recent history; see [History and rerun](#history-and-rerun).
- **Profiler:** retained profiles after a profiled run; see [Profiling](#profiling).
- **Grey Hack:** game installation, BepInEx, hook, and session state, plus **Set Up or Update Grey Hack...**. Desktop windows share the daemon's game-watch service for `greybel.createIngame.port`.
- **Simulator:** current and saved worlds; see [Mock environment](#mock-environment).
- **Health:** doctor checks and fixes; see below.

Simulator and Health start collapsed. Health expands when it finds a problem, and pane expansion persists.

![The Overview after a profiled run, with the selected function's timings in the editor](../apps/ts/greybel-vs/assets/overview.png)

With native programs, a status row shows daemon startup, its running port, or a failure with **Retry**. The window connects to the daemon on activation and reconnects after a crash, stop, or replacement. Features needing the daemon show **Needs the daemon** while disconnected.

### Health

**Health** groups the same checks as [`greybel doctor`](cli.md#doctor): programs, toolchains, daemon, Grey Hack, and hook connection. Tooltips explain each check and show details. A check with a fix has **Fix**; other checks name the manual step.

Checks and fixes run in the daemon's `greybel-doctor` task, so no `greybel` CLI is required. The extension's programs update with the extension, so the pane offers no `update-greybel`. Without native programs, the pane explains the limitation and offers installation when possible.

## Commands

Open the Command Palette with `Ctrl+Shift+P` (`Cmd+Shift+P` on macOS). Many commands also appear in editor or Explorer context menus.

| Command | Action |
|---|---|
| **Greybel: Build entries** | Build entries checked in Overview, defaulting to all manifest entries. |
| **Greybel: Build file from context** | Build the active or selected file. |
| **Greybel: Run entry** / **Debug entry** | Run or debug the selected entry, defaulting to the first. |
| **Greybel: Run file from context** / **Debug file from context** | Run or debug the active or selected file. |
| **Greybel: Import into Grey Hack** | Import an active file or selected file/folder without building. Desktop only. |
| **Greybel: Preview output** | Open the TextMesh Pro preview. |
| **Greybel: API reference** | Open the searchable API reference. |
| **Greybel: Snippets** | Open a game-script snippet in a new document. |
| **Greybel: Create greybel.json** | Create and open a manifest, detecting its entry when possible. Replacement requires confirmation. |
| **Greybel: Share** | Upload the active file, its dependencies, and the manifest, then copy a web-editor link. |
| **Greybel: Select profile** | Select the active project's profile. |
| **Greybel: Select entry** | Select the entry used for Run, Debug, and Import. |
| **Greybel: Select entries to build** | Select build entries; selecting none builds all. |
| **Greybel: Create launch configurations** | Add a launch configuration for each manifest entry, and for each entry and profile, to `launch.json`, then open it. |
| **Greybel: Reset the simulated world** | Regenerate the world and discard its saved state. |
| **Greybel: Set up Grey Hack** | Open game setup. Desktop only. |

The editor's **Greybel: Transform** submenu contains **Transform**, **Uglify**, **Beautify**, and **Transform to clipboard**. **Greybel: Go to error** selects the next error in the current file.

## Project configuration

The CLI, MCP server, VS Code, and web editor read the same optional `greybel.json`. Put it in the workspace-folder root for VS Code settings synchronization. Paths are relative to the project folder.

```json
{
  "entries": ["src/main.src"],
  "build": {
    "mode": "Default",
    "output": "build",
    "variables": { "files": [".env"], "values": { "NAME": "value" } }
  },
  "run": {
    "seed": "test",
    "params": [],
    "memoryLimit": 1024
  },
  "profiles": {
    "release": { "build": { "mode": "Uglify" } }
  }
}
```

Every field is optional. VS Code validates values and reports errors at their line and column; it does not provide manifest-key completion or descriptions. See [Projects and profiles](cli.md#projects-and-profiles) and [the schema](../schemas/greybel/model.schema) for all fields and defaults.

### Multiple projects

The language server discovers nested manifests and watches for changes. Each file uses its nearest manifest; absolute imports start at that project's folder. Project source settings take precedence over client configuration, while files outside a project use client settings.

Workspace analysis excludes each project's `exclude` glob and build output. Open output files are still checked. The server indexes imports and symbols for other files to support workspace symbols, quick fixes, and path completion. A file reports at most 1,000 diagnostics followed by a count of additional problems.

Two-way settings synchronization applies only to each workspace folder's root manifest. Nested manifests configure the language server without being copied into VS Code settings.

### Main fields

| Field | Meaning |
|---|---|
| `entries` | Build and run entries; Overview can select their use. |
| `extensions` | Omitted import extensions in resolution order; default `src`, `gs`, `ms`. |
| `strictMode` | Reject syntax Grey Hack does not accept; default `false`. |
| `syntax` | Enable or disable named syntax features. |
| `exclude` | Type-analysis exclusion glob; default `**/{node_modules,.*}/**`. Build output is also excluded; `.gitignore` is not read. |
| `diagnostics` | Severity overrides by code: `off`, `error`, `warning`, `information`, or `hint`. |
| `format` | `indentation`, `indentationSpaces`, and `retainParentheses`. |
| `build` / `run` | Build, deployment, world, argument, memory, and variable settings. |
| `profiles` | Named `build` and `run` overrides. |

### Diagnostics

Diagnostics have codes shown in the Problems panel. Common codes include:

| Code | Default | Reports |
|---|---|---|
| `syntax-error` | error | Unparseable code. |
| `unresolved-reference` | error | An unknown variable or native. |
| `invalid-annotation` | warning | An unreadable or ineffective comment tag. |
| `missing-import` / `cyclic-import` | error | Missing files or dependency cycles. |
| `call-arity-mismatch` / `call-signature-mismatch` | warning | Excess arguments or incompatible annotated arguments. |
| `dead-code-after-terminator` | warning | Code after a terminating statement or exhaustive branches. |
| `call-of-non-callable` / `index-of-non-indexable` | error | Operations incompatible with the value. |
| `type-mismatch` / `annotation-signature-mismatch` | error | Values incompatible with bounds or annotations. |
| `unused-local` / `unused-parameter` | warning | Variables never read. |
| `shadowing` / `self-assignment` | warning | Hidden variables or assignment to itself. |
| `unknown-member` / `private-member` | warning | Unknown or inaccessible members. |
| `const-assignment` / `scope-assignment` | error | Assignment to a constant, `globals`, or `locals`. |
| `missing-let` | off | First assignment without `let` or `const`; enable it explicitly. |
| `implicit-any` | off | Missing types that produce `any`. |
| `unknown-envar` | warning | An `#envar` or `#if` name the project does not set. |
| `export-outside-module`, `mixed-once-load`, `misplaced-include-once` | error | Invalid module or loading structure; builds and runs refuse these. |

The `greybel.typeAnalyzer.diagnostics` setting lists every code and accepted severity; its authoritative enum is in the [extension manifest](../apps/ts/greybel-vs/package.json). New diagnostics in this release are summarized in [Upgrading](upgrading.md#new-errors-and-warnings).

### Profiles

Use **Greybel: Select profile**, the status bar, or Overview's **Profile** selector. The selection is stored as `greybel.profile`, not in the manifest; a launch configuration's `manifestProfile` overrides it for that run. Objects merge by key; arrays and scalars replace inherited values. `extends` applies a parent profile first.

### Settings synchronization

Project-backed settings synchronize between a workspace root's `greybel.json` and workspace/folder settings:

- Manifest values take precedence at startup.
- Changing a project-backed workspace or folder setting writes the manifest.
- Editing the manifest updates folder settings.
- User settings apply when the manifest provides no value.
- Invalid JSON is not synchronized.

Editor features and user-specific settings are not written to the manifest, including feature switches, environment type, message-hook ports, argument prompting, error-popup suppression, watch mode, destination prompting, and automatic deployment.

## Transform and build

### Transform a file

Transform commands use the active editor text without bundling dependencies. **Transform** uses `build.mode`; **Uglify** and **Beautify** override it; **Transform to clipboard** does not change the document.

`Default` removes comments, `Uglify` minifies and optimizes, and `Beautify` applies `format`. `obfuscation` draws Uglify's short names from an expanded, non-ASCII character set. See [Output modes](cli.md#output-modes) for the other build options.

### Build a project

**Build file from context** starts at the selected file; **Build entries** uses the checked entries. Builds save open files, resolve dependencies, and replace `build.output` (default `build`). `build.outputName` renames a single-file build's entry; include its extension for in-game auto-compilation.

Enable `greybel.transpiler.watch` to rebuild when project sources change. Output files do not trigger another build.

![The build folder after a build, with the program and its installers](../apps/ts/greybel-vs/assets/build.png)

### Dependencies

Greybel resolves relative imports from the importing file, omitted extensions in `extensions` order, and absolute paths from the project folder. It supports `#include`, `#include_once`, `#import`, and `import_code`; dependency cycles are errors.

See [Source imports and directives](cli.md#source-imports-and-directives) for their behavior and [Syntax extensions](cli.md#syntax-extensions) for language additions.

### Installers

Installer generation and auto-compilation are enabled by default. A build writes `installer0.src` and further numbered installers, split at `build.installer.maxChars` (default and maximum 160,000). Copy each installer's code into Grey Hack, then compile and run it to recreate the build there.

- `build.autoCompile` compiles the program and deletes deployed sources.
- `build.installer.allowImport` permits runtime `import_code` after auto-compilation.
- `build.ingameDirectory` sets the in-game destination (default `/root/`).

### Import or deploy to Grey Hack

These features require desktop and the [message-hook setup](greyhack-integration.md).

- `greybel.createIngame.active` deploys every build while retaining local output. `greybel.createIngame.port` selects the hook port (default 7777), and `build.deploy.allowImport` applies to auto-compiled deployments.
- **Greybel: Import into Grey Hack** copies a file or folder unchanged. A build output folder uses its recorded source-map destinations so `import_code` paths resolve.

Both use `build.ingameDirectory`. Enable `greybel.transpiler.ingameDirectoryPrompt` to choose the destination for each build or import.

## Run and debug

### Mock environment

The default `Mock` environment generates a world from `run.seed`; identical seeds produce identical initial worlds. Programs run as the player's user `test`; `run.user: "Root"` selects root. `get_shell("root", "test")` returns the local root shell.

Native debug sessions share the daemon's saved world for each seed with other windows and CLI commands. `greybel.daemon.port` defaults to 41741. `greybel.world.idleTimeout` defaults to 600 seconds; 0 disables it. Worlds default to `greybel/worlds` in the user's data folder. When the daemon is older than the extension, the window prompts to update it (**Update the daemon**) once no runs or builds use it, or offers to stop them; `greybel.daemon.autoUpdate` updates it without confirmation when nothing uses it.

`greybel.world.folder` selects another folder, either absolute or relative to the first workspace folder; `~` is not expanded. A relative path without a workspace folder fails. `GREYBEL_WORLDS` must be absolute in this context.

**Greybel: Reset the simulated world** regenerates the world and interrupts its programs, including those in other windows. Overview can list and delete saved worlds; deleting a running world warns that programs will stop.

Web and WebAssembly-fallback worlds are in memory and window-specific. `run.memoryLimit` sets MiB per program, `run.programName` sets its binary name, and `run.lineLimits` configures long-line splitting.

The simulation does not require Grey Hack, but game-specific behavior can differ.

### In-game environment

Set `greybel.interpreter.environmentType` to `In-Game`. `greybel.interpreter.port` defaults to 7777. Execution and debugging require single-player, desktop, and the setup in [Grey Hack integration](greyhack-integration.md).

### Arguments and environment variables

Each run prompts for arguments and splits them on spaces by default. Set `greybel.interpreter.useDefaultArgs` to `true` to use `run.params` without prompting. `run.variables` supplies run-time `#envar` values independently of `build.variables`; see [Environment values](cli.md#environment-values).

### Debugging

Debug commands enable breakpoints, stepping, pausing, stack traces, variable inspection and editing, conditional and hit-count breakpoints, and logpoints. Evaluate code in Debug Console while stopped.

Set breakpoints on executable, non-empty lines, or create `launch.json`:

```json
{
  "type": "greyscript",
  "request": "launch",
  "name": "Greybel: src/main.src",
  "program": "${workspaceFolder}/src/main.src"
}
```

**Create launch configurations** in Overview's **Project** pane, the command of the same name, and **Run and Debug**'s **create a launch.json file** generate such a configuration for each `greybel.json` entry, and one for each entry and profile, such as `Greybel: src/main.src (wad)` with `"manifestProfile": "wad"`. The command adds only names that `launch.json` lacks, so it preserves existing configurations. `manifestProfile` selects the run's `greybel.json` profile in place of `greybel.profile`; without it, runs use `greybel.profile`.

![A run paused at a breakpoint, with its local variables and call stack](../apps/ts/greybel-vs/assets/breakpoint.png)

### History and rerun

**Jobs** lists running jobs and the latest 20 ended jobs across reloads. Expand a row for its inputs, outputs, exit state, and other result details. **Run again**, **Debug again**, and **Build again** reuse the launch configuration against current files and manifests. **Open output** opens an ended run's retained preview.

### Profiling

Set `"profile": true` in a launch configuration or use **Run with profiling**. **Profiler** shows function calls, self time, total time, and, when applicable, wait time. Selecting a source function opens its definition.

`greybel.profiler.codeLens` is enabled by default and shows the latest profile's self time and call counts above source functions. Editing a document clears its outdated lenses until another profile is recorded.

### Terminal and output preview

Program I/O uses the `greybel` pseudo-terminal. TextMesh rich text becomes ANSI where possible, so some formatting can differ.

The terminal sends presses and repeats without key-up events. `greybel.interpreter.keyReleaseDelay` (`run.keyReleaseDelay`, default 300 ms) controls inferred release for terminal-extension key state. See [Keys in the terminal](cli.md#keys-in-the-terminal) and the terminal-extension guide for timing limitations. On macOS, VS Code shows the accent menu instead of repeating letters such as A and S; run `defaults write com.microsoft.VSCode ApplePressAndHoldEnabled -bool false` and restart VS Code to make them repeat.

Open **Greybel: Preview output** before a run for TextMesh Pro rendering. Each run also stores its final screen after the last clear, capped at 2,000 entries, for later **Open output**.

![The Doom example in the output preview](../apps/ts/greybel-vs/assets/preview.gif)

### Script windows

`create_window` opens a tab when the program shows its window, in simulated and in-game runs. The tab takes focus and uses Grey Hack's default theme, UI pixels, and event rules. Closing it sends `close`; it also closes when the program closes the window or the run ends. During a paused debug session, events wait for execution to continue.

`run.streaming` lists the streaming modes (`ip`, `url`, `email`, `bank`) whose addresses simulated windows censor. In-game runs follow the player's settings. The script-windows guide documents widgets and events.

## Comment documentation

Comment annotations add signatures and types to hover, completion, and diagnostics:

```js
// Greet a user.
// @example greet("Ada", 1)
// @param {string} name - Display name.
// @param {string|number} id - User identifier.
// @returns {string} - The greeting.
greet = function(name, id)
  return "Hello, " + name
end function
```

Function types use `(name: number, string) => string` or `function(name: number, string): string`. Strings and numbers can be literal types, `[string, number]` describes a tuple-like list, and `value is Dog` declares a type guard.

Use `@type` and `@property` for runtime object types and `@define` to assign a documented type. Virtual types describe tooling-only interfaces:

```js
// @vtype Repository
// @extends map
// @property {string} name

// @define {Repository}
users = {}
```

Supported tags include `@description`, `@example`, `@param`/`@params`, `@returns`, `@deprecated`, `@type`, `@vtype`, `@typedef`, `@extends`, `@property`, `@function`, and `@define`.

### Ignoring diagnostics

`// @ignore` on its own line suppresses diagnostics on the next code line; after code it suppresses that line. `// @ignore-file` suppresses the file. Optional comma- or space-separated [diagnostic codes](#diagnostics) limit their scope:

```greyscript
// @ignore native-override
print = function(text)
  globals.log.push(text)
end function

result = undocumented_call // @ignore unresolved-reference
```

An unknown code produces `invalid-annotation`. Quick fixes can add these comments and extend existing code lists.

## Other tools

### API reference

**Greybel: API reference** opens searchable documentation beside the editor. Examples can be inserted into the active document.

![A search in the GreyScript API reference](../apps/ts/greybel-vs/assets/api-browser.png)

### Snippets, sharing, and errors

- **Greybel: Snippets** opens a selected game script in a new document.
- **Greybel: Share** uploads the active file, all transitive dependencies, and `greybel.json`, including unsaved changes, then copies a web-editor link.
- **Greybel: Go to error** moves to the next error, wrapping at the end.

## Troubleshooting

### Greybel commands are missing

Open a `.src`, `.gs`, or `.ms` file. Activation and many context menus require the GreyScript language.

### The entry commands cannot find an entry

Set `entries` in `greybel.json` or use a file-from-context command. Paths are project-relative; the first entry runs unless another is selected.

### An import cannot be resolved

Check path case and `extensions` order. Relative paths start at the importing file and absolute paths at the project folder. Use a build, not a transform, when dependencies must be bundled.

### `greybel.json` changes do not apply

Confirm valid JSON in the workspace-folder root and check whether a selected profile overrides the changed setting.

### A mock run sees old files or world state

Programs share a saved world with other windows and CLI commands. **Greybel: Reset the simulated world** discards its changes without deleting source files on disk.

### Grey Hack import, deployment, or in-game execution fails

Use desktop, start Grey Hack, and inspect **Health**. Match `greybel.createIngame.port` or `greybel.interpreter.port` to the hook port. See [Grey Hack integration](greyhack-integration.md).

### Execution error popups are distracting

Set `greybel.interpreter.silenceErrorPopups` to `true`. Errors still appear in the pseudo-terminal.

## Related documentation

- [CLI guide](cli.md)
- [Grey Hack integration](greyhack-integration.md)
- [Greybel VS changelog](../apps/ts/greybel-vs/CHANGELOG.md)
- [GreyScript API documentation](https://documentation.greyscript.org)
