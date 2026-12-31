---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
---

References, definitions and renames are much faster in projects with many imports.

The language server analyzed every file that imports the current one, directly or indirectly, as a program of its own. It now skips those that already run in another analyzed program.
