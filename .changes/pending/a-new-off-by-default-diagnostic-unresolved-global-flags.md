---
rs/greybel-type-analyzer: minor
ts/greybel-vs: minor
ts/greybel-editor-web: minor
---

A new off-by-default diagnostic, unresolved-global, flags a globals.<name> read or call for a name with no global slot and no map built-in; globals.<name> = ... still declares the slot first. The VS Code and web editor settings schemas list the new code.
