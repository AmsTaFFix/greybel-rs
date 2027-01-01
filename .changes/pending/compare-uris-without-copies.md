---
rs/vscode-uri: patch
---

Comparing and hashing URIs no longer copies their paths.

A file path with a drive letter was copied with the letter in lower case for every comparison, which a language server does for each file it looks up. Equality, order and hashes are the same as before among themselves.
