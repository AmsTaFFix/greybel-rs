---
name: greyscript-qa
description: Tests and debugs GreyScript programs for the game Grey Hack in Greybel's simulated world with the Greybel MCP tools. Use when asked to test a Grey Hack script, write test cases, reproduce or track down a bug, check a fix, verify terminal output and rich-text rendering, test keyboard-driven programs that use poll_input or programs with a script window (create_window), or test programs that work together through files or network services. Needs the run and session toolsets, on an MCP server started with greybel mcp --tools all or with run,session in its --tools list.
metadata:
  generator: greybel
---

# GreyScript QA

Find out whether a GreyScript program does what it should, and why not when it doesn't, by running it in Greybel's simulated Grey Hack world.

## Workflow

1. **Learn what the program should do**: its arguments, its input, its output, what it changes in the world (files, users, processes). Read the entry file and `greybel.json`.
2. **Check first.** `check` the entry file; analyzer errors often explain a failure without running anything.
3. **Write cases** with `run_tests`: the normal path, missing or wrong `params`, empty or unexpected `input`, and API results that can be `null` or error strings. Use `expected_output` for exact output, `contains`/`excludes` otherwise, and `expected_exit: "crash"` where a runtime error is the expected result.
4. **Look at the output** for programs with formatted or colored output: `run` with `report: "summary"` for counts and layout notes, `report: "styles"` to add each line's styles, `screenshot: true` for the picture and `screenshot_path` to save it (`ignore_overlaps` for layouts that overlap on purpose). Fix wrapping, overlaps, short-line gaps, text outside the window, and lines split or dropped by the terminal's limits.
5. **Drive interactive programs** with `input` for `user_input` and timed `keys` for `poll_input`. A `poll_input` loop reads the keyboard at most once per 250 ms; calls blocked by that interval return an empty string without restarting it. Give the loop a quit key so the run ends before the timeout. `keys` times count from `keys_from`; the result lists keys and frames in seconds since the program started, so they compare directly. Act in a script window with `window_events` (typing, clicks, changes, submits, closing) and check it with `expected_window` and `expected_events`; `at_wait` ties an action to the program's n-th `wait_event` or `poll_event` read, so the case doesn't depend on timing. When the next input depends on what the program printed, use a `session_start` session and respond to each prompt with `session_input`.
6. **Test cooperating programs** together with the `programs` of `run`, with `start_delay_seconds` to order them, or as sessions in one `group` to give each input as it goes and start the next one when `session_wait` sees `until_output`. Use `world` to inspect the files and services they create; a fixed `seed` reproduces the same world between runs.
7. **Debug a failure** with `run` and `breakpoints`: a breakpoint (with a `condition` for loops) before the failing line and `watch` expressions for the values involved. To inspect state at a stop or step, start a session of kind `debug`; a normal `run` session can also pause and resume an unresponsive program. A `repl` session tries API calls step by step.
8. **Report** each case's result, the steps to reproduce every failure, the cause when found, and what wasn't tested. Simulation isn't the game: name what only the real game can confirm, and use `greyhack-qa` for that.

## References

- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [Running programs](references/running.md): `run`, `params`, `input`, `keys`, script windows, rich text, terminal limits
- [Testing and debugging](references/testing.md): `run_tests` with window checks, `run` with `programs` or breakpoints, `world`
- [Interactive sessions](references/sessions.md): input on request, pausing, stepping, evaluating
- [Checking and fixing code](references/diagnostics.md): `check`, quick fixes, `@ignore`, strict mode
