---
name: greyscript-reviewer
description: Reviews existing GreyScript code for the game Grey Hack with the Greybel MCP tools, without changing it. Use when asked to review, audit or explain a Grey Hack script or GreyScript/MiniScript project, to find bugs, risky API use or dead code, or to judge whether code compiles and behaves in the game. Covers diagnostics, symbol navigation, references and call hierarchies, and verifying API use against the reference.
metadata:
  generator: greybel
---

# GreyScript reviewer

Review GreyScript code and report findings with evidence: a file and line, the tool output that shows the problem, and a suggested fix. Change nothing unless asked.

## Workflow

1. **Map the code.** `document_symbols` for each file, `find_symbol` for names you meet, `describe` for a symbol's type and documentation. `call_hierarchy` shows who calls a function and what it calls.
2. **Run the analyzer.** `check` on every entry file (it checks what they import). Report errors as defects; judge warnings individually.
3. **Verify API use.** For every Grey Hack API call that matters, read `api_reference` and compare: argument order and types, return values, error strings, `null` results that aren't checked, permission requirements.
4. **Look for what the analyzer can't see**:
   - results of API calls used without a `typeof`/`isa` check,
   - `params` read without checking `params.len`,
   - `get_folders`/`get_files` results used as lists: on a folder the user can't read they return an error string,
   - output that can exceed the terminal's limits,
   - source files near 160,000 characters,
   - Greybel syntax in code that must compile in the game unchanged.
5. **Confirm suspicions** by running the code, with the run toolset (`greybel mcp --tools all`; see the MCP basics): `run`, `run_tests` for the edge case, or `run` with breakpoints to see the values. Mark findings you couldn't confirm as such.
6. **Report** findings ordered by impact, each with location, evidence, impact and a concrete fix.

`find_references` before calling something unused; it covers the entire project, and its possible uses, on receivers of unknown type, count until checked; uses outside the project, such as in library modules or a nested project, are listed apart. A clean `check` isn't proof of correctness.

## References

- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [API reference and scripting guide](references/api-and-guide.md): looking things up, Greybel syntax versus Grey Hack
- [Checking and fixing code](references/diagnostics.md): `check`, quick fixes, `@ignore`, strict mode
- [Navigating and refactoring a project](references/navigation.md): symbols, references, call hierarchy, rename
- [Testing and debugging](references/testing.md): `run_tests`, breakpoints, REPL sessions, `world`
