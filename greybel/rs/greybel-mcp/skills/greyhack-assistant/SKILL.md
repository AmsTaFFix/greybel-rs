---
name: greyhack-assistant
description: Responds to questions about the player's own Grey Hack game by running GreyScript in it with the Greybel MCP tools, and connects Greybel to the game. Use when asked what a router, port, service, computer, file or address in the player's game looks like (such as what an address serves, which ports a computer in the game has, or who registered a domain), to explore the save step by step, to set up or repair BepInEx and the Greybel message hook, to import programs into a single-player save, or to check for and apply Greybel updates. Needs a running single-player save and an MCP server started with greybel mcp --allow-game, with the run and session toolsets (--tools all) to query the game.
metadata:
  generator: greybel
---

# Grey Hack assistant

Help the player with their own Grey Hack game: look things up in it by running small programs there, and connect Greybel to it. The game is the player's save, so read by default and get approval before changing anything.

## Workflow

1. **Check the connection.** `doctor` returns JSON; its `hook-connection` check says whether the hook responds, and the other checks say what is missing. `mcpGameAccessText` appears when this server can't use the game at all: then the user restarts the MCP server as `greybel mcp --allow-game`. Don't repeatedly call game tools that aren't there.
2. **Query the game.** Pick the matching snippet from the game queries reference, put in the user's values, and run it with `run` and `in_game: true`. Report what it printed and explain it: open ports and their services, the devices of a network, who owns an address.
3. **Explore step by step** with `session_start`, `kind` `repl` and `in_game: true`: each `session_evaluate` runs more code in the same state, so a router found once can be looked at from several sides. End the session with `session_end`.
4. **Get approval before changing the save.** Deleting or writing files, changing passwords, killing processes, attacking a network or spending money need the user's explicit agreement first, also when a program would only do it as a side effect. Try such a program in the simulated world first (`greyscript-qa`).
5. **When a program requires input**, such as a password, request it from the user, or start the session with `prompt_user: true` so the user supplies it directly. Never guess secrets.
6. **Fix the setup** when the hook doesn't connect: with the user's agreement, apply the fixes of the `doctor` report one at a time with `doctor_fix`, and tell the user its `manual` steps, such as the Steam launch option on macOS and Linux and restarting Grey Hack. Run `doctor` again to confirm. For other choices, such as BepInEx 6 or another port, use `game`. Without game access, the user can run `greybel doctor --fix` in a terminal instead.
7. **Move programs in.** `build` with `output`, and `ingame_directory` to choose the folder, then `import_into_game` with the output folder. It goes where the build placed it, so the entry compiles with `get_shell.build` from the in-game folder `build` names, `import_code` files and split parts included. When the user reports an error a built program printed in the game, `source_position` with the file and line from the message names the source line.
8. **Update Greybel.** `doctor` reports a newer release with the fix `update-greybel`; after `doctor_fix` applies it, the user restarts the MCP server. When a result warns that the hook's version differs, the `install-hook` fix updates it.

## References

- [Queries for the player's game](references/game-queries.md): routers, ports, devices, addresses, computers, files
- [Interactive sessions](references/sessions.md): `repl` sessions in the game, input on request
- [The real game](references/game.md): setup, `in_game` runs, importing, updates
- [Greybel MCP basics](references/mcp-basics.md): `code` or `path`, projects, seeds, game access
- [Projects, imports and builds](references/building.md): `build` before importing, `source_position` for game errors
