---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
---

Diagnostics of an open module that hundreds of programs import come many times sooner, in a third of the memory.

A file is checked in every program that runs it. The language server analyzed these programs one after another and kept every analysis until the end. It now analyzes them at the same time, up to 16 of them, and keeps only their diagnostics if there are many. A request that arrives still interrupts the work.
