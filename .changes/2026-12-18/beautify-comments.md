---
rs/greybel-core: minor
rs/greybel-transpiler: patch
rs/greybel-cli: patch
---

- `greybel build` in beautify mode preserves comments in maps and lists at their entries and brackets, a file header above the empty line that follows it, and comments after `class` and `switch` lines and their `end`, instead of moving them to a neighbouring statement or dropping them.
