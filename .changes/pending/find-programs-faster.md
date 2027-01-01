---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
---

A request in a file that hundreds of programs run no longer spends most of its time on finding these programs.

The files on the way to the programs are kept in a set, not searched one by one.
