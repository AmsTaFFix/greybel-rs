# language-server

## 2.0 · 2026-12-31

### Major changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

## 1.0 · 2026-12-18

### Patch changes

- - `greybel.json` is defined by the typedef schema `schemas/greybel/model.schema`; no JSON Schema is generated or published. `greybel-project` (Rust, and the new TypeScript package) reads it: defaults apply, values are checked against their bounds, unknown settings, diagnostic codes and syntax features fail, and errors name the path, line and column. A `$schema` key is accepted and ignored; `format.indentationSpaces` is 1–16.
  - `build.split` (`{ "active": false, "maxChars": 160000 }`) splits oversized build output at line breaks into files joined by `import_code`; VS Code exposes the same settings as `greybel.transpiler.split.active` and `.maxChars`.
  - `build.assets` (`{ "files": [], "exclude": [], "ingameFolder": "assets" }`) copies data files matching glob patterns unchanged into the build output, the simulated world and the game; each must be text of at most 160,000 characters, and programs find the folder through `#envar ASSET_FOLDER`. A per-project `.greybel-assets-<key>` MD5 record makes launches and in-game builds write only missing or changed assets and delete removed ones, in single-player and multiplayer. VS Code exposes the settings as `greybel.transpiler.assets.*`.
  - `build.assets.bundle` (`{ "module": "assets-bundle.src" }`) joins the assets into files of at most 160,000 characters (`.greybel-bundle-<key>.1`, ..., with the same per-project key as the asset record, so projects bundling into one folder retain their own parts), filled in path order without splitting an asset, and generates `module` before transpiling: it exports `FILES`, `TABLE` (each asset's file, offset and length) and `read(path)`, which returns an asset's content without the message hook or the terminal extension. `greybel`, the MCP, VS Code and the web editor build, import and run a bundled project with its bundle files instead of the separate assets.
  - `build.pack` turns PNG images into DEFLATE-compressed upload files for `greybel.upload` and generates a GreyScript module exporting `FILES`, `PALETTE` (the entry's palette for `scene.palette`), `PACK` (a `scene.ImagePack` that takes free image ids when the module loads, so entries need no ids) and `IMAGES`; a build refuses to replace a generated file without its mark. Builds and launches write and upload these files, and `greybel pack [output] --level N` and the MCP `pack` tool do the same without a build.
  - `run.features` (default `["terminal-extension"]`) lists the Greybel features a simulated run enables; the `Feature` enum names them. An empty list runs with a vanilla Grey Hack terminal: no terminal-extension command responses or execution, `greybel.init` shows its "Press any key to continue" prompt and returns 0 and command lines print as text, so a program's fallback can be tested. VS Code exposes it as `greybel.features`.
  - `Project::open` / `Project.open` open a project in one step: the nearest `greybel.json`, the profile and the `#envar` values. The CLI, MCP, VS Code and the web editor use it.
  - VS Code and the web editor read `greybel.json` with greybel-project; the language server no longer handles `custom/project`. VS Code reports invalid values at their line and column, the web editor completes and describes `greybel.json`, and both start a new one from `BaseManifest`. A project without `greybel.json` uses its defaults.
  - Language-server settings are defined by `schemas/language-server` and reuse `greybel.json`'s source settings: `{ "source", "features", "inlayHints" }`. A section the server can't read is reported, and the previous settings remain.
  - **Upgrade (greybel-lsp settings):** `fileExtensions` → `source.extensions`; `strictMode`, `syntax` → `source.*`; `typeAnalyzer.exclude`, `.diagnostics` → `source.exclude`, `.diagnostics`; `transpiler.beautify.*` → `source.format.*` (`keepParentheses` → `retainParentheses`); `formatter`, `autocomplete`, `hoverdocs`, `diagnostic` → `features.formatting`, `.completion`, `.hoverDocumentation`, `.diagnostics`; `typeAnalyzer.inlayHints` → `inlayHints`. Rust `greybel_lsp::Settings` is `LanguageServerSettings`.
  - **Upgrade (greybel-project):** `Project::read`, `discover`, `with_profile`, `read_variables` and `variable_files` are replaced by `Project::open`; `Manifest::schema()` is removed; `diagnostics` and `syntax` are records keyed by `DiagnosticCode` and `SyntaxFeature`.
  - Project-relative paths in `greybel.json` (`entries`, `exclude`, `build.output`, `build.outputName`, `build.assets`, `build.pack`, `build.variables.files`, `run.variables.files`, and the same in profiles) must use `/` and must not start with a drive letter, also on Windows; a `\` or `D:` path is reported as an error naming the setting.
  - VS Code writes `greybel.json`, when it syncs settings into it or creates it, by renaming a complete draft over it, so the language server, runs and watched builds never read a partly written file.
  - A `greybel.json` that is deleted and written again retains its settings: VS Code's settings sync no longer writes the settings it cleared for the deleted file into the new one.
