---
rs/greybel-lsp: patch
---

Requests wait until the language server has found the files of the workspace.

The server asks the client for its settings first. Until the answer came, a request was answered from the one file it names, so references or a rename could miss every other file.

The search for projects skips files that are not manifests. It waited for them without end when a client returned them.
