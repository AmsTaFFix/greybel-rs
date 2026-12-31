---
rs/greybel-documents: patch
rs/greybel-transpiler: patch
---

Programs whose files share many dependencies build much faster.

Building or running a program no longer takes twice as long for every level of files that share their dependencies through `#import`, `#include_once` or `import_code`. Uglify builds now decide which literals and native functions to shorten by how often the build writes them.
