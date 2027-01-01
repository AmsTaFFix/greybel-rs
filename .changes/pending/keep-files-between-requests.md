---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
---

The language server keeps the files of a project in memory between requests, and reads and indexes them on several threads.

After each references or rename request it dropped every file that no open document needs, and the next request read, parsed and linked all of them again, one after another. Files up to 32 MB of text now stay in memory with their syntax trees if the server reads the files itself. It still compares them with the disk before it uses them, so a change that the editor does not report is seen.
