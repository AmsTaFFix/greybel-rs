---
rs/greybel-runtime: patch
rs/greybel-mcp: patch
---

- In the simulator, frame times, `frames` `at_seconds` and key press times count from the program's first statement instead of from before compiling and installing it, so a long program or a busy machine no longer shifts which frame a time selects.
