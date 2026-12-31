---
rs/greybel-core: patch
rs/greybel-documents: patch
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
---

Opening a file no longer reanalyzes unchanged programs that import it.

The language server caches the diagnostics of closed programs until one of their files or settings changes. Analyzing a program with many imports is also faster.
