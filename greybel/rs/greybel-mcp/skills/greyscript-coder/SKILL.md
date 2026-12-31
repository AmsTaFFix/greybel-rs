---
name: greyscript-coder
description: Writes and changes GreyScript code for the game Grey Hack with the Greybel MCP tools. Use when asked to write, extend, port or fix a Grey Hack script or GreyScript/MiniScript program (.src, .gs, .ms files), to add a feature, to fix an error message or a failing run, or when a question needs the Grey Hack API. Covers looking up the API and the scripting guide, checking code and applying quick fixes, and trying code in the simulated world.
metadata:
  generator: greybel
---

# GreyScript coder

Write GreyScript that works in Grey Hack, verified with the Greybel MCP tools rather than from memory.

## Workflow

1. **Understand the request and the project.** If there is a project, read the files involved (`document_symbols` lists a file's functions and variables) and its `greybel.json`. Note whether the code must compile in the game unchanged (`strictMode`) or may use Greybel's syntax.
2. **Look up every API you use.** `api_search` finds names, `api_reference` gives signatures, return values and error strings. Read the guide for language rules you are unsure of; the `errors` chapter lists the common traps.
3. **Write the code** in small steps. Check API results that can be `null` or an error string before using them.
4. **Check it.** `check` after every change; fix every error and the warnings that point at real mistakes. On files, `quick_fixes` and `apply_fix` apply the editor's fixes.
5. **Run it** (`run` and sessions need the run and session toolsets, `greybel mcp --tools all`; see the MCP basics). `run` with realistic `params`, `input` and `keys`, and `window_events` for a program with a script window (`create_window`); when the output's look matters, add `screenshot: true`. Try unknown API behaviour in a session of kind `repl` first.
6. **Hand over** with what you verified (checks, runs, tests) and what you couldn't, such as behaviour only the real game shows.

For tests of the finished change, use the `greyscript-qa` workflow; for project structure and builds, `greyscript-architect`.

## Rules

- Never invent API names: GreyScript isn't Python or JavaScript. `api_search` before using anything you haven't looked up in this session.
- Strings are immutable, lists and maps are passed by reference, indexes start at 0, `params` contains the program's arguments, and a function stored in a variable is called by reading it: write `@f` to pass it without calling it. The `functions` and `errors` chapters explain these.
- A module loaded with `#import` runs inside a function: a function defined inside one of its top-level functions can't read the module's top-level names (`check` reports `module-top-level-read`), so read them in the top-level function and pass them on, or assign them to globals. Only such a module has `module`: write `export` and `module.exports` in imported files, never in an entry file or a file it includes (`check` reports `export-outside-module`).
- Limit each source file to Grey Hack's 160,000 characters.
- Put data the program reads at run time (maps, tables, pictures encoded as text) in `build.assets` files rather than in the code; see `references/building.md`.
- Don't claim something works because `check` is clean; run it.

## References

- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [API reference and scripting guide](references/api-and-guide.md): looking things up, Greybel syntax versus Grey Hack
- [Checking and fixing code](references/diagnostics.md): `check`, quick fixes, `@ignore`, strict mode
- [Running programs](references/running.md): `run`, `params`, `input`, `keys`, script windows, rich text, terminal limits, Greybel's terminal extension modules
- [Interactive sessions](references/sessions.md): `repl` sessions, input on request
