---
rs/greybel-mcp: minor
rs/greybel-cli: minor
rs/greyhack-script-window: none
---

`greybel mcp --tools` selects the toolsets the MCP server lists, by default fewer than before.

The option (or `GREYBEL_MCP_TOOLS`) accepts `code`, `build`, `run`, `session`, `world`, `setup` or `all`. The default is now `code,build,world,setup`, about 4,500 tokens of tool schemas instead of 31,000, so the server fits clients with small context windows; add `--tools all` to list the `run` and `session` tools as before. The server's instructions name the omitted toolsets and how to enable them, `--allow-game` still adds the game tools, and `greybel mcp call` reaches every tool. Tool and field descriptions are shorter, with each enum value described once per field and behaviour details moved into the skill references: `--tools all --allow-game` lists its 38 tools in 85 KB of JSON instead of 128 KB, and the default in 18 KB instead of 25 KB.
