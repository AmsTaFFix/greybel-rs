# Upgrading from the previous release

| Product | From | To |
|---|---|---|
| `greybel` CLI, with its MCP server | 0.2.0 | 1.0.0 |
| VS Code extension (Greybel VS) | 3.1.0 | 4.0.0 |
| Message hook (`greyhack-message-hook`) | 2.0.0 | 3.0.0 |
| Setup wizard (`greyhack-setup`) | 0.2.0 | 0.3.0 |
| Language server (`greybel-lsp`) | 0.1.1 | 1.0.0 |

This page lists only what you have to change. Each product's `CHANGELOG.md` lists everything new.

## Steps

1. Install greybel 1.0.0 (`greybel update` with 0.2.0, or the archive from [GitHub Releases](https://github.com/ayecue/greybel-rs/releases)), Greybel VS 4.0.0, or both.
2. Close Grey Hack and install message hook 3.0.0: `greybel doctor --fix install-hook`, the **Fix** button in VS Code's Health pane, or setup wizard 0.3.0. Message hook 2.0.0 doesn't work with this release.
3. Rename commands, options and settings as listed below.
4. Run `greybel doctor` or open VS Code's Health pane, and fix what it reports.
5. Check your projects for the [new errors and warnings](#new-errors-and-warnings).

## Greybel CLI: 0.2.0 to 1.0.0

| 0.2.0 | 1.0.0 |
|---|---|
| `greybel update` | `greybel doctor --fix update-greybel` |
| `greybel update --check` | `greybel doctor` |
| `greybel setup …` (every subcommand) | `greybel game …` |
| `--world-port PORT` (default 41740) | `--daemon-port PORT` or `GREYBEL_DAEMON_PORT` (default 41741) |
| `greybel world serve` | Removed; the daemon starts world servers. To run one yourself: `greyhack-world-server --seed test`. |
| `greybel world reset --world-port PORT` | `greybel world reset --seed SEED` |

`setup` and `update` have no aliases in 1.0.0. If a command reports a daemon of another version, run `greybel daemon update`.

**Programs.** `greybel` now starts its other programs (`greybel-daemon`, `greybel-runtime`, `greybel-builder`, `greybel-doctor`, `greyhack-world-server`, `greyhack-game-watch`, `greybel-lsp`) from the toolchain store, `greybel/toolchains/1.0.0` in the user's data folder. The first command that needs them installs them from the release archive beside `greybel`, or downloads them. To install them ahead, for example before working offline, run `greybel doctor --fix install-toolchain`. VS Code uses the same store. The programs aren't signed yet: see [If macOS or Windows blocks the programs](cli.md#if-macos-or-windows-blocks-the-programs).

**`greybel game --json`** (formerly `setup --json`): each line is an object named after its event instead of having a `type` field.

| 0.2.0 | 1.0.0 |
|---|---|
| `{"type":"progress","message":"…"}` | `{"progress":{"message":"…"}}` |
| `{"type":"error","message":"…"}` | `{"error":{"message":"…"}}` |
| `{"type":"status","status":{…},…}` | `{"status":{"status":{…},…,"defaultPort":7777}}` |
| `{"type":"done",…}` | `{"done":{…}}` |
| `"readiness":{"kind":"ready","port":7777}` | `"readiness":{"Ready":{"port":7777}}` |
| `{"kind":"noBepInEx"}`, `{"kind":"noHook"}` | `{"NoBepInEx":{}}`, `{"NoHook":{}}` |
| `{"kind":"wrongHook",…,"major":5,"assembly_name":…}` | `{"InvalidHook":{…,"major":"Stable","assemblyName":…}}` |
| BepInEx `"major": 5`, `6` | `"major": "Stable"`, `"Beta"` |

The format is defined by [schemas/greyhack-setup/model.schema](../schemas/greyhack-setup/model.schema).

## MCP server

- Replace `--world-port PORT` with `--daemon-port PORT` in your MCP client's configuration.
- Tools reject arguments their schema doesn't declare instead of ignoring them.
- In-game tools need message hook 3.0.0.
- `greybel mcp` no longer lists the `run` and `session` tools by default, only the `code`, `build`, `world` and `setup` sets. Add `--tools all` to your MCP client's configuration to retain the previous tools ([toolsets](cli.md#mcp-server)).

## VS Code extension: 3.1.0 to 4.0.0

- **Setting:** `greybel.world.port` (default 41740) is replaced by `greybel.daemon.port` (default 41741); the old setting is ignored. No other setting was removed or renamed.
- **Programs:** the extension is now one package without native programs. On first start it offers to install its programs into the shared toolchain store (**Greybel: Install Greybel's programs**). Until then it runs WebAssembly versions, without Grey Hack and with an unsaved world.
- **World folder:** a relative `greybel.world.folder` is now relative to the first workspace folder.
- **`greybel.json`:** VS Code reports invalid values at their line and column, but no longer completes or describes its keys. While the file is invalid, Run, Debug, Build and Import show a warning with **Go to error** instead of starting.
- **Command titles** changed; the command IDs and key bindings didn't:

  | 3.1.0 | 4.0.0 |
  |---|---|
  | Greybel: Build root file | Greybel: Build entries |
  | Greybel: Run root file | Greybel: Run entry |
  | Greybel: Debug root file | Greybel: Debug entry |
  | Greybel: API documentation | Greybel: API reference |
  | Greybel: Import file into the game | Greybel: Import into Grey Hack |
  | Greybel: Reset the mock world | Greybel: Reset the simulated world |

## Message hook: 2.0.0 to 3.0.0

- **Reinstall** with Grey Hack closed: `greybel doctor --fix install-hook`, `greybel game hook install`, the Health pane's **Fix** button, or setup wizard 0.3.0. Hook 3.0.0 uses version 2.0 of the protocol; Greybel reports hook 2.0.0 as using another protocol version.
- **Apple Silicon with BepInEx 5:** set the game's Steam launch option to `/usr/bin/arch -arm64 /bin/sh "<game folder>/run_bepinex.sh" %command%`, so the game runs natively. `greybel doctor` shows it with your game folder.
- The hook supports Grey Hack 0.9.7449 and still loads on versions without script windows.
- Running and debugging programs need single-player; the hook refuses them in multiplayer and says why.

## Setup wizard: 0.2.0 to 0.3.0

Use wizard 0.3.0: it installs message hook 3.0.0. Wizard 0.2.0 installs 2.0.0.

## Language server: 0.1.1 to 1.0.0

These changes apply to editors other than VS Code that start `greybel-lsp --stdio` themselves. See [Editor setups](../ide-setups/README.md) for Neovim, Emacs and Helix. The `greybel` settings section is now `{ "source", "features", "inlayHints" }` ([schemas/language-server/model.schema](../schemas/language-server/model.schema)):

| 0.1.1 | 1.0.0 |
|---|---|
| `fileExtensions` | `source.extensions` |
| `strictMode` | `source.strictMode` |
| `syntax` | `source.syntax` |
| `typeAnalyzer.exclude` | `source.exclude` |
| `typeAnalyzer.diagnostics` | `source.diagnostics` |
| `transpiler.beautify.indentation`, `.indentationSpaces` | `source.format.indentation`, `.indentationSpaces` |
| `transpiler.beautify.keepParentheses` | `source.format.retainParentheses` |
| `formatter` | `features.formatting` |
| `autocomplete` | `features.completion` |
| `hoverdocs` | `features.hoverDocumentation` |
| `diagnostic` | `features.diagnostics` |
| `typeAnalyzer.inlayHints` | `inlayHints` |

## GreyScript and greybel.json

### New errors and warnings

Existing code can trigger these. Each code can be set in `diagnostics` of `greybel.json` or VS Code's `greybel.typeAnalyzer.diagnostics`. Errors marked "refused" also stop builds and runs.

| Code | Level | Reported for | Fix |
|---|---|---|---|
| `export-outside-module` | Error, refused | `export` in an entry file or a file it includes | Move it into a file loaded with `#import`. |
| `mixed-once-load` | Error, refused | A file loaded with both `import_code` and `#include_once` | Load it one way. |
| `misplaced-include-once` | Error, refused | A file loaded by several `#include_once`, one of them inside a function or block | Move each to the top level. |
| `import-code-in-block` | Warning | `import_code` inside a function or block of the main program | Move it to the top level. |
| `invalid-annotation` | Warning | An unknown type name, `@param` for a missing parameter, or a tag not directly above a function | Correct or remove the tag. |
| `duplicate-declaration` | Error | A type or class name declared twice, or named like an API type; `window`, `container` and `widget` are new API types | Rename the class or type. |
| `unreachable-local` | Error | Reading a local of a function two or more levels up | Pass the value on, or use `globals`. |
| `module-top-level-read` | Error | A function nested two or more levels below an imported module's top level that reads a top-level name | Pass the value on, or use `globals`. |
| `module-global-read` | Warning | The same read when the entry file assigns a global of that name | Pass the value on, or use `globals`. |
| `scope-assignment` | Error | Assigning to `globals` or `locals` | Assign to their entries, such as `globals.name = value`. |
| `outer-assignment` | Warning | Assigning to `outer` | Assign to its entries. |
| `impossible-typeof` | Warning | `typeof` compared with an API type name such as `"metaxploit"` | Compare with what `typeof` returns, such as `"MetaxploitLib"`. |
| `ambiguous-typeof` | Warning | `typeof` compared with a name two classes share | Rename one class. |
| `unknown-member` | Warning | Now also unknown members of strings, lists and numbers | Correct the name. |
| `call-signature-mismatch` | Warning | Now also outside strict mode, against annotated parameters | Correct the call or disable the diagnostic. |
| `unknown-envar` | Warning | `#envar NAME` that the project doesn't set | Set it in `build.variables`. |

A `super.constructor` call inside a condition or loop, or a second one, is now a syntax error in a class with a base class and instance fields.

The shorthand `if` messages now say "shorthand 'if'" instead of "single-line 'if'". Update tools that match the old text.

### Behaviour changes

- **Types** are visible only in the file that declares them, in files it includes or that include it, and through its `#import`, `import_code` and `#include type` targets. Add `#include type "path"` where a type no longer resolves.
- **Class instances** carry a `classID`, so `typeof(instance)` returns the class name, such as `"Dog"`, instead of `"map"`. Update tests against `"map"`.
- **Class fields:** a subclass's instance fields are now assigned after its `super.constructor` call, so they override the base class's fields of the same name. Before, the base class's value won.
- **`import_code` in modules:** a file that a module loads with `import_code` now runs once at program start, also in built programs, where it previously wasn't loaded in the game.
- **`get_greybel_util()`** is removed. Use `#import admin from "greybel:admin"` (simulator only).
- **`export`** in a file that a module includes adds to the module's exports instead of replacing them.
- **`class`** starts a class only at the end of an assignment line (`name = class`) or before `extends` or `implements`; anywhere else it's a syntax error.
- **Line breaks inside string literals** are rejected, with Grey Hack's message, in code compiled in the simulated world, such as launched programs and `import_code` sources. Project builds still accept them.

### greybel.json

No setting was removed or renamed, but the file is read more strictly:

- Unknown diagnostic codes and syntax feature names are errors.
- Paths must use `/`, also on Windows: write `src/main.src`, not `src\main.src`.
- Values are checked against their bounds, such as `build.installer.maxChars` (1,000 to 160,000).

## Saved worlds

Worlds saved by greybel 0.2.0 and Greybel VS 3.1.0 open unchanged.

## For tool authors

Each crate's and npm package's `CHANGELOG.md` lists its API changes. The message hook uses the `greyhack` protocol 2.0, and this release's terminal pages and programs use `io` 2.0, which doesn't connect to 1.x.
