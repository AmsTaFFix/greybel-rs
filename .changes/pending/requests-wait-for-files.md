---
rs/greybel-lsp: patch
---

Requests wait until the language server has read the files of the workspace.

The server asks the client for its settings first. Until the answer came, a request was answered from the one file it names, so references or a rename could miss every other file. In the web server, requests now also wait for the texts that the client sends. `shutdown` answers the requests that still wait with an error.

The search for projects skips files that are not manifests. It waited for them without end when a client returned them.
