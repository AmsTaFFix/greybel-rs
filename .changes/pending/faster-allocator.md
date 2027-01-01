---
rs/greybel-lsp-stdio: patch
---

The language server analyzes a program in about a quarter less time.

It spent a quarter of an analysis in the system's memory allocator on Windows, and now brings its own (mimalloc).
