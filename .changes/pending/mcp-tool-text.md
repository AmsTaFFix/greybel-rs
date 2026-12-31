---
rs/greybel-mcp: patch
---

MCP: instructions, tool descriptions and skill references drop security-flavoured phrasing.

The instructions frame the simulated world's accounts through `run.user` (`Root` or `User`) and the shell that user's `get_shell` call opens, instead of "root shell" (the `ROOT_SHELL` const becomes `WORLD_SHELL`); `guide_search`'s topic list and query example, the `greyhack-assistant` skill's trigger examples, the `world` reference and the MCP basics reference follow the same wording.