---
rs/greybel-symbols: minor
rs/greybel-core: minor
rs/greybel-documents: minor
rs/greybel-transpiler: minor
rs/greybel-interpreter: minor
rs/greybel-type-analyzer: minor
rs/greybel-project: minor
rs/greybel-lsp: patch
rs/greybel-mcp: patch
schema/greybel: patch
ts/greybel-project: minor
ts/greybel-vs: patch
ts/greybel-api-reference-web: patch
ts/greyscript-textmate: minor
---

- **`#include_once "path"`** and its comment form `//include_once "path"` add a file's code to the main program once, however many files load it; a build writes the code into the program's own file. A file that only one `#include_once` loads works like `#include` there; two or more uses of one file must each be at the top level of their files (`misplaced-include-once`), and its types reach the files that include it as with `#include`.
- `import_code` and `#include_once` run a file once in the main program in the type analyzer, the simulator and builds alike: a file that a module (`#import`) loads runs at program start with its names as globals, a file loaded in the main program runs at its first site, and a file loaded by a file loaded once runs right before it. A build now writes the `import_code` of a file that a module loads into the entry file, so the file runs in the game.
- **`import-code-in-block`:** the type analyzer warns about an `import_code` inside a function or block of the main program, where Grey Hack inserts the file, so its code runs each time the block runs, with the function's locals.
- **`mixed-once-load`:** a file loaded with both `import_code` and `#include_once` is an error in the type analyzer, and builds and runs refuse the program.
- Simulator runs refuse a cycle through `#include`, `#include_once`, `#import` or `import_code`, as builds do, instead of skipping the directive that closes it.
- Formatting preserves `//include` and `//import` instead of writing them as `#include` and `#import`.
- `ModuleGraph::once_plan` and `OncePlan` describe where the files loaded once run, for every consumer of a module graph.
- Path completion, hovers, links and folding cover `#include_once`, `//include_once`, `//include` and `//import`, and the TextMate grammar highlights the new directives.
