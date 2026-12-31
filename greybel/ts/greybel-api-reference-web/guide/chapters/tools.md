# Tools

Greybel's tools parse GreyScript with [Greybel extensions](#guide-greybel), execute programs in a simulated Grey Hack environment, and build programs for the game. They share the parser, interpreter, and type analyzer, providing consistent checks and behavior across interfaces.

## Visual Studio Code

The [greybel-vs](https://marketplace.visualstudio.com/items?itemName=ayecue.greybel-vs) extension is available from the Visual Studio Marketplace and [Open VSX](https://open-vsx.org/extension/ayecue/greybel-vs). It recognizes `.src`, `.gs`, and `.ms` files.

Its language server provides syntax highlighting, completion, inline documentation, diagnostics, type-analysis results, definition and reference navigation, and formatting. Commands in the command palette (`Ctrl+Shift+P`) and file context menus run or debug programs, build or transform source, import files into the game, and open API documentation, command snippets, and a terminal preview. Debugging supports breakpoints, stepping, and variable inspection in the simulated environment or in a single-player game. The extension runs in desktop and web editors.

## Command line

The `greybel` command provides project builds, execution, debugging, imports, image packing, and related tools:

| Command                         | Purpose                                                                                                                                                                                                                                                                            |
| ------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `greybel build [file] [output]` | Builds one file or files matched by a glob such as `"src/*.src"`, including imports, into `build/`. `-u` uglifies, `-b` beautifies, `--no-installer` skips the installer files written by default, and `--create-ingame` creates the build in a single-player or multiplayer game. |
| `greybel execute [file]`        | Executes a program in the simulated environment (`-s` sets the seed and `-p` sets params), in a single-player game (`--env-type in-game`), or with the terminal debugger (`-d`, `--break FILE:LINE`).                                                                              |
| `greybel repl`                  | Evaluates code interactively in the simulated environment.                                                                                                                                                                                                                         |
| `greybel import <path>`         | Imports a file or folder into a single-player or multiplayer game without building it.                                                                                                                                                                                             |
| `greybel ui`                    | Opens the [web editor](https://editor.greyscript.org).                                                                                                                                                                                                                             |
| `greybel mcp`                   | Starts the Model Context Protocol server described below.                                                                                                                                                                                                                          |

Run `greybel <command> --help` for all options. Other editors can use the standalone `greybel-lsp` language server over standard input and output.

## Configuration

A project stores shared settings in `greybel.json`. The CLI, MCP server, language server, and VS Code extension read this file; the extension's project settings remain synchronized with it. Command-line options override corresponding configuration values, while unspecified settings retain their defaults.

```json
{
  "entries": ["src/main.src"],
  "extensions": ["src", "gs", "ms"],
  "build": {
    "mode": "Uglify",
    "installer": { "active": true },
    "variables": { "files": [".env"], "values": { "RENDERER": "scene" } }
  },
  "run": { "seed": "test", "params": ["--verbose"], "memoryLimit": 1024, "variables": { "files": [".env"] } }
}
```

`entries` specifies the default starting files for `greybel build` and `greybel execute` when no file argument is supplied. Editors complete and validate the file.

The `build` settings:

| Setting | Default | Effect |
|---|---|---|
| `output` | `"build"` | Output folder of builds, relative to the project folder; an output folder given to `greybel build` is the base folder it goes into. Editors and code analysis skip it. |
| `outputName` | none | File name of the built entry, for a build of one entry. |
| `mode` | `"Default"` | `Default` keeps the formatting without comments, `Uglify` minifies, `Beautify` formats as `format` says. |
| `ingameDirectory` | `"/root/"` | In-game folder the build runs from. |
| `autoCompile` | `true` | Compiles an installed or deployed build in the game and deletes its source files. |
| `installer` | `{ "active": true, "allowImport": false, "maxChars": 160000 }` | Installer scripts that recreate the build in the game, split at `maxChars` (1,000 to 160,000); `allowImport` lets the program they compile import code. |
| `split` | `{ "active": false, "maxChars": 160000 }` | Splits an output file longer than `maxChars` into parts joined by `import_code`. |
| `disableLiteralsOptimization`, `disableNamespacesOptimization` | `false` | Keep repeated literals, or names, when uglifying. |
| `excludedNamespaces` | `[]` | Names uglifying keeps. |
| `obfuscation` | `false` | Lets shortened names use an expanded set that includes non-ASCII characters. |
| `multilineStrings` | `"Replace"` | How builds write strings with line breaks: `Replace`, `Concatenation` or `Join` (Greybel chapter). |
| `assets` | no files | Data files that go into the game with the build (section Assets). |
| `pack` | `[]` | PNG images packed into upload files for `greybel.upload` (Greybel libraries chapter, section Packed images). |
| `deploy` | `{ "allowImport": false }` | `allowImport` lets a program built in the game with `--create-ingame` import code. |
| `variables` | `{ "files": [".env"] }` | Values of `#envar` and `#if`, described below. |

`build.variables` sets the values of `#envar` and `#if` for builds and `check`, and `run.variables` those of runs. Each has two fields: `files`, project files of `NAME=value` lines (default `[".env"]`), and `values`, names mapped to text, which override the files. Names go inside `values`: `"variables": { "RENDERER": "scene" }` is rejected, `"variables": { "values": { "RENDERER": "scene" } }` sets it.

### Assets

Data that a program reads at run time, such as maps, level tables or pictures encoded as text, can ship as assets instead of being written into the code, so it doesn't count against a script's 160,000 characters or its parse time:

```json
{
  "entries": ["src/main.src"],
  "build": { "assets": { "files": ["maps/*.txt", "gfx/**"], "exclude": ["gfx/draft/**"], "ingameFolder": "assets" } }
}
```

`files` and `exclude` are glob patterns relative to the project folder. Every pattern in `files` must match a file, and each asset must be text of at most 160,000 characters. `ingameFolder` (`assets` by default) is relative to `build.ingameDirectory`, or absolute; each asset retains its path relative to the project within it, so with the default `/root/` directory `maps/e1m1.txt` becomes `/root/assets/maps/e1m1.txt`. A program finds the folder through `#envar ASSET_FOLDER`, which ends in `/`:

```greyscript
map = get_shell.host_computer.File(#envar ASSET_FOLDER + "maps/e1m1.txt").get_content
```

A build copies the assets into its output folder and its installer, and deploys them with an in-game build; auto-compilation does not copy them. Every run, in the simulated world or the game, writes them before the program starts. Each asset folder contains one `.greybel-assets-<key>` per project, Greybel's record of the assets that project uploaded and a hash of each one's content; `<key>` derives from the project folder. A launch or in-game build writes only new or changed assets, deletes the assets the project no longer has (only those its record lists, never other files, so projects can share an asset folder), and reports `Assets: 3 written, 114 unchanged, 1 deleted.` An asset edited in the game is written again when its hash differs from the project asset. Deleting the record does not force unchanged assets to be written. Simulated runs start as a normal user by default, who can't read `/root`; use an absolute `ingameFolder` in the user's home, such as `/home/test/assets`, or `run.user: "Root"`.

## Running a program

A run builds the program, with the files it includes, imports, and loads through `import_code`, into a binary in its user's home folder: `~/myprogram`, named by `run.programName` (`--program-name` on the command line). The program runs as that binary, so `program_path` names it and `launch(program_path)` starts the program again. The binary includes a source map of where each of its lines came from, so a runtime error names the file and line it was written on, and breakpoints stop in every file. In the simulated world the binary remains like one built with `build`; in the game it exists only while the run lasts, and a file of that name that isn't a binary is not modified, in which case the program can't launch itself.

## Simulated world administration

The simulator provides the module `greybel:admin`, which exports Greybel's `admin` object, or `null` when the host turns it off. Only the simulator has it: a build, its installer and a run in the game refuse a program that imports it, with an error such as ``main.src: `greybel:admin` exists only in Greybel's simulator; a build for Grey Hack or a run in the game can't import it.``

The utility is for setting up and inspecting the simulated world. `admin` controls the clock, tick and date, creates and lists networks, takes snapshots, changes economy state, and performs zero-day and debug-offer actions that are interface-only in the game. `admin.network(public_ip)` returns an `adminNetwork` for adding or removing computers, managing NPCs and administrators, and changing network settings, shares and library reports. Its `computer(lan_ip)` returns an `adminComputer` for shells and logins, NPC sessions, devices, services, ports and library versions.

For example, set the date and advance the world clock:

```
#import admin from "greybel:admin"
admin.set_date("01/Jan/2004 - 00:00")
print current_date
admin.tick(60)
print current_date
```

Or obtain a shell on the current computer through its administrative handle:

```
#import admin from "greybel:admin"
computer = admin.network(get_router.public_ip).computer(get_shell.host_computer.local_ip)
shell = computer.shell(active_user)
print shell.host_computer.local_ip
```

Differences from the game:

- Missions are generated, placed and accepted, but direct mission play and mission completion, including evidence, rewards, karma and reputation, are not simulated.
- Generated worlds are not seed-identical to the game's, and values the game seeds randomly, such as GUIDs, differ.
- Actions that exist only in the game's interface are exposed through the admin methods.

## Profiles

Profiles define named overrides for `build` and `run` settings. Profile values replace base values object key by object key. The `extends` property derives a profile from another profile.

```json
{
  "build": { "installer": { "active": false } },
  "profiles": {
    "release": { "build": { "mode": "Uglify", "obfuscation": true } },
    "ingame": { "extends": "release", "build": { "ingameDirectory": "/home/user/" } }
  }
}
```

Select a profile with `--profile` or `GREYBEL_PROFILE` on the command line, `profile` in an MCP tool request, or **Greybel: Select profile** and the status bar in VS Code.

## Game connection

Building into the game with `--create-ingame` and importing files with `greybel import` or the extension work in both single-player and multiplayer through the message hook. The message hook is a BepInEx plugin that listens on port 7777 by default. The setup wizard installs BepInEx, the plugin, and its configuration through either a window or its command-line interface.

Executing a program in the game with `greybel execute --env-type in-game`, including in-game debugging, is available only in single-player. In multiplayer, the game's interpreter runs on the server.

A build created in the game with `--create-ingame`, or the corresponding extension setting, is written to an in-game folder. With `autoCompile`, the build is also compiled and its source files are deleted afterward.

## MCP server

`greybel mcp` exposes Greybel tools over the Model Context Protocol for assistants that develop GreyScript. Available operations include searching and reading this API reference, checking and transforming code, building programs, and running them in the simulated environment with the project's `greybel.json`. By default the server lists only the tools for looking things up, checking, navigating and building code, the simulated world and the setup check, which fit an assistant with a small context window; `greybel mcp --tools all` adds the tools that run programs and drive interactive sessions, and `--tools` also takes a list of sets such as `code,build,run`. The `--allow-game` option additionally permits running programs in the game and importing files into it. The server also offers Agent Skills, workflows that tell an assistant which tools to use for writing, reviewing, testing and structuring code and for the real game; `greybel skill install` writes them into `.agents/skills` for assistants that read skills from a folder.
