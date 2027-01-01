---
rs/greybel-lsp: patch
---

A request that arrives before the language server has found the files of the workspace waits for them.

The server asks the client for its settings first. Until the answer came, a request was answered from the one file it names, so references or a rename could miss every other file.
