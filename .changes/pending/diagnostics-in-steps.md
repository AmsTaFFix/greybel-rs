---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

Diagnostics of a file that hundreds of programs run come in steps, the first within seconds.

The language server checks the 16 smallest programs first, among them the file's own test, and publishes what they report. It goes on with the others on a quarter of the processor's threads, at most four, and publishes again when they add a diagnostic, and at the end. A message that arrives stops the analyses under way, no longer only those that had not started. A client that supports versions of diagnostics gets a publication for each version of an open file, also if nothing changed.
