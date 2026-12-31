---
rs/greybel-builder: patch
rs/greybel-mcp: patch
rs/greybel-cli: patch
schema/greybel-build: patch
ts/greybel-builder: patch
---

- Importing a build's output folder into Grey Hack (MCP `import_into_game`, `greybel import`, **Greybel: Import into Grey Hack**) puts its files where the build placed them, read from its `.greybel-source-maps.json`, so the program compiles in the game: the built files, split parts and `import_code` files included, go into the build's in-game folder, and installer scripts and assets into the build folder.
