---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

The diagnostics of a module that many programs import no longer wait for all of these programs.

The analysis of the modules that programs reach only by `#import` checks each of them once. To that the language server adds what the 16 smallest programs of the module find, such as a member missing in a value that only a test passes. The other programs are asked only if these 16 define each variable or member that the module itself lacks. Left out are the variables of a program that a variable of the module shadows, and an error that only a bigger program finds. A hover over such a module, a completion in it and its signature help also read that analysis, so that a parameter without a type shows what the calls of all modules pass.