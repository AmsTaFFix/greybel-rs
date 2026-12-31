---
rs/greybel-core: patch
rs/greybel-transpiler: minor
rs/greybel-type-analyzer: major
rs/greybel-interpreter: minor
rs/greybel-project: minor
rs/greybel-mcp: patch
rs/greybel-lsp: patch
ts/greybel-project: minor
ts/greybel-vs: patch
ts/greybel-api-reference-web: patch
---

- An `export` in a file that a module includes adds to the module's `module.exports` instead of replacing it, so the exports written before the `#include` remain, in the simulator, in builds and in `check`.
- A built module that exports nothing gives `#import` an empty map, as in the simulator, instead of `null`.
- `MapOrigin::Exports` is the type analyzer's origin of the `module.exports` map that a module starts with.
- **`export-outside-module`:** `export` works only in a file loaded with `#import` and the files it includes. In an entry file and the files it includes, the type analyzer reports it as an error, and builds and simulator runs refuse the program and name the line, instead of building a program that stops with `Undefined Identifier: 'module'`. `greybel.json`'s `diagnostics` and the VS Code setting accept the code, and the guide explains the rule.
- `check` and the language server also analyze a file as part of each `greybel.json` entry that runs it, so an entry that another entry imports gets the diagnostics of both roles. In a project with `greybel.json` entries, a non-entry file outside every entry's import graph is analyzed as a module, the way `#import` would load it, so a new module gets no `export-outside-module` error before it is imported.
