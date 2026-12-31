---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
---

Finding references, going to a definition and renaming are much faster in projects where many files import each other.

The language server analyzed every file that imports the current one, directly or indirectly, as a program of its own. It now skips those that already run in another analyzed program.
