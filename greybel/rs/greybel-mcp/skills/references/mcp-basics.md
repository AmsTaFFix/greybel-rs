# Greybel MCP basics

Rules every Greybel MCP tool follows.

## Direct calls without an MCP client

If the client does not show the tools, or the server omits their toolset, use `greybel mcp call TOOL '{"field":"value"}'` as a fallback. The arguments may instead be a JSON file path or `@FILE`. The command accepts the server's daemon, worlds, message-hook and `--allow-game` options, prints result text, and exits non-zero on tool errors. It lists image results; add `--image-folder FOLDER` to save them as numbered image files. For example:

```sh
greybel mcp call run '{"code":"print(\"hi\")","screenshot":true}' --image-folder screenshots
```

## Toolsets

A server lists only the toolsets it was started with. Without `--tools`, `greybel mcp` lists the `code`, `build`, `world` and `setup` sets. `run`, `run_tests` and `benchmark` need the `run` set, and `session_start` and the other session tools the `session` set: a server started with `run,session` in its `--tools` list, such as `greybel mcp --tools code,build,world,setup,run,session`, or with `greybel mcp --tools all`. The server's instructions name the sets it omits. When a task needs an omitted tool, tell the user how to enable it, and until then call it with `greybel mcp call`, which reaches every tool.

## Source: `code`, `path` or `project`

Tools that take a program (`check`, `build`, `run`, `run_tests`, `session_start`, each of the `programs` of `run`) accept `path` or `project`; all except `build` also accept `code`. `code` may be combined with `project`, but `path` cannot be combined with another source. With no source, the tools use the current folder's project.

- `code`: GreyScript source as text. Without `project`, it runs as `code.src` in the MCP server's folder. With `project`, its virtual `code.src` is in the first entry's folder or the folder selected by `entry`, and the project's imports, settings, assets and packs apply.
- `path`: a file on disk. Its imports resolve from the file, and its project is found from it.
- `project`: a project folder or its `greybel.json`. Select one of its `entries` with `entry`, either as listed (`src/main.src`) or by file name (`main.src`). Other tools can omit `entry` for a one-entry project; `build` omits it to build every entry.

```json
{ "project": "/home/me/tools", "entry": "scanner.src" }
```

Omit the others. An empty or blank optional text field counts as absent, so `"path": ""` next to `code` is fine, but don't put source code into `path`.

`build` takes no `code`. `quick_fixes` and `apply_fix` take files only; `document_symbols` also accepts a public library module such as `greybel:scene`.

## Project

A file's project is the folder of the nearest `greybel.json` at or above it; code uses the server's folder. The project supplies the entries, import extensions, build mode, `run.seed`, `run.params`, `run.user`, `#envar` values, diagnostic levels (`diagnostics`), `strictMode` and the `syntax` features that are turned off. A new project is created with `greybel init` in a terminal. Read the `tools` chapter of the guide (`guide_read` with `chapter: "tools"`) for every setting.

- `profile` selects a named profile of `greybel.json`; omit it for the base settings.
- `variables` overrides `#envar` values, such as `{"MODE": "debug"}`.
- `params` replaces the project's `run.params` for that run.

## Simulated world

`run`, `run_tests`, `session_start` and `world` use a simulated Grey Hack world. The same `seed` gives the same world; the default is the project's `run.seed`, `test`. Worlds persist per seed between runs, so files a program writes stay for the next run with that seed. Programs that run at the same time with one seed, such as sessions or the `programs` of one `run`, share its world and see each other's files and services. A program runs as a computer user: `run.user` in `greybel.json` (`"Root"` or `"User"`, the default) sets it, and `get_shell("root", "test")` opens that user's shell on the player's computer. `world` with `action: "list"` lists saved worlds; `action: "delete"` removes one after the user's agreement, with `stop: true` required to stop a running world and interrupt its programs.

Runs time out after `timeout_seconds`: 10 by default, at most 120.

## Game tools

`import_into_game`, `doctor_fix`, `game` and `run`, `run_tests`, `session_start` or `benchmark` with `in_game: true` reach the real game or change the installation. They require a server started with `greybel mcp --allow-game`; `doctor` says when that access is absent in `mcpGameAccessText`. Don't request that the user enable it unless the task needs the real game.
