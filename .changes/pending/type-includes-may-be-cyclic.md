---
rs/greybel-type-analyzer: patch
---

`#include type` may lead back to the including file without a "Cyclic import" error.

It reads only types and runs no code, and the build already accepted such files.
