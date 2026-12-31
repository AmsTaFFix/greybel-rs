---
ts/greybel-vs: patch
rs/greybel-daemon-server: patch
---

- `greybel.world.folder` is a full path or one relative to the first workspace folder. A relative setting without an open workspace folder, or a relative `GREYBEL_WORLDS`, fails the run with a message naming it instead of saving worlds relative to VS Code's own folder. On Windows, the folder's drive letter is written in uppercase, as the CLI writes it, so both use the same world server.
- VS Code and the `greybel` commands share one world server for a worlds folder, however its path is written.
- The Overview's list of saved worlds updates whether a world is running as soon as its world server starts or stops.
