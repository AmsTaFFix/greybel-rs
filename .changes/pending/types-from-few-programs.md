---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
---

Hover, completion and signature help stay fast in a file with an unresolved variable that hundreds of programs run.

Each program can define the variable with another type, so these requests read all of them. They now read up to eight, analyzed at the same time. A type that only another program gives the variable is not shown.
