---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

The diagnostics of a module that hundreds of programs run take a third of the time.

The modules that programs reach only by `#import` are analyzed once, without a program around them. The analysis of a program continues from that result: it runs the program's own files, then only the functions of the modules that read something the program changed. The language server finds these modules by itself. A project without them, a program with a class of its own, and the time until the modules are analyzed again after a change of one keep the analysis of one program at a time. References, definitions, implementations, rename, moves of a member, and the call and type hierarchies always use that one, which finds more of the uses through values of unknown type. The `implicit-any` reports, which are off by default, can differ in a few places between the two.

A change of a shared module outside a program makes the cached diagnostics of the program outdated if the report on the module in question changed, or, for the program's own files, always.
