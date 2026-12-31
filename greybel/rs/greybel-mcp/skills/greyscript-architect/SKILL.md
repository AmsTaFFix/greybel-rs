---
name: greyscript-architect
description: Plans and restructures GreyScript projects for the game Grey Hack with the Greybel MCP tools. Use when asked to set up a Greybel project or greybel.json, split a large Grey Hack script into modules, design a program made of several cooperating programs, choose between include, include_once, import and import_code, rename or move code across files, build a project for the game, or limit files to Grey Hack's size limit.
metadata:
  generator: greybel
---

# GreyScript architect

Shape a GreyScript project so it stays readable, builds for Grey Hack and fits the game's limits.

## Workflow

1. **Survey the project.** Read `greybel.json` and its `entries`; `document_symbols` and `find_symbol` show what each file defines; `call_hierarchy` and `find_references` show how files depend on each other. A project without `greybel.json` gets one from `greybel init` in a terminal.
2. **Decide the module layout.**
   - One `#import` module per concern, exporting only its public functions.
   - `#include` for shared constants.
   - `#include_once` for helpers that several modules share; their names become globals.
   - `import_code` where a file must stay separate in the game.
   - Limit each file to well under 160,000 characters; `build` warns about built files above it unless `build.split.active` splits them at line breaks.
3. **Design multi-program systems explicitly.** Grey Hack programs on one computer share only the file system (and slow mail), so define the files they exchange, who writes and who reads, and how a reader notices new data. `launch` runs another program and waits for it to end; `get_custom_object` shares a map between a program and the programs it launches. List each program in `entries`, then try them together (with the session toolset): `session_start` with `project` and `all_entries: true` starts all of them in one group and one world.
4. **Restructure safely.** `rename` with `dry_run: true` first; move code between files by hand, then `check` every entry file and fix what moved.
5. **Build.** `build` each entry, without `output` to review the result or with `output` to write it. Choose `mode` (`Uglify` for the smallest files) and `installer` for builds the user pastes into the game. For output over the game's file limit, set `build.split` to `{ "active": true, "maxChars": 160000 }` and make sure no single line exceeds `maxChars`.
6. **Verify** the restructured program behaves as before, with the run toolset (`greybel mcp --tools all`; see the MCP basics): run the existing `run_tests` cases, or use the `greyscript-qa` workflow to create new ones.

## References

- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [Projects, imports and builds](references/building.md): `greybel.json`, the import forms, the size limit, `build`, `transform`
- [Navigating and refactoring a project](references/navigation.md): symbols, references, call hierarchy, rename
- [API reference and scripting guide](references/api-and-guide.md): looking things up, Greybel syntax versus Grey Hack
