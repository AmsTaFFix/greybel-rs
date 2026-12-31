---
name: greyhack-qa
description: Tests GreyScript programs in the real game Grey Hack through Greybel's message hook with the Greybel MCP tools, and compares the game's behaviour with Greybel's simulated world. Use when asked to confirm that a script works in Grey Hack itself, when a program behaves differently in the game than in the simulation, or before releasing a script to other players. Needs a running single-player save and an MCP server started with greybel mcp --allow-game --tools all, or with run,session in its --tools list.
metadata:
  generator: greybel
---

# Grey Hack QA

Confirm in the real game what the simulated world can't: the game's own compiler, its current API behaviour and its terminal.

## Workflow

1. **Check the game connection.** `doctor`: the `hook-connection` check must be `ok`, and `mcpGameAccessText` must be absent. Otherwise use the `greyhack-assistant` workflow first.
2. **Test in the simulation first** (`greyscript-qa`): it is faster, repeatable and can't damage a save. Reuse the cases you ran there.
3. **Run the same cases in the game** with `run` and `in_game: true`, with the same `params`, `input` and `window_events`, and compare the terminal text, and the script window of a program that opens one, of both runs. On macOS a fully covered game window can slow the game to about one frame per second; the result says so, and timing needs the window visible. For input latency, give `keys` with `keys_from` and `frames` with `changes`: the key list and the frames count from the program's start, so the latency is the first changed frame's time minus the key's listed time.
4. **Compare** the results case by case. For each difference, find the smallest program that shows it and run it both ways; the cause is usually an API detail the simulation models differently, a permission, or state of the save (files, users, network).
5. **Debug a difference in the game** with `run`, `breakpoints` and `in_game: true`, or a session of kind `debug` with `in_game: true` to stop, step and evaluate in the game's own interpreter. A `repl` session evaluates calls in persistent state. Sessions also respond to the game's prompts one at a time.
6. **Test a build as players get it**: `build` with `output`, `import_into_game` the output folder, which goes where the build placed it, then compile the entry from the in-game folder `build` names with `get_shell.build` and launch it, with `run` and `in_game: true`.
7. **Report** what was confirmed in the game, each difference with its smallest reproduction (useful as a Greybel bug report when the simulation is wrong), and what changed in the save.

Programs run in the user's own save: avoid deleting files, changing passwords or attacking networks in it unless the user asked for that.

## References

- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [The real game](references/game.md): setup, `in_game` runs, importing, updates
- [Running programs](references/running.md): `run`, `params`, `input`, script windows, terminal limits
- [Testing and debugging](references/testing.md): `run_tests` cases to repeat in the game
- [Interactive sessions](references/sessions.md): debugging and `repl` sessions in the game
