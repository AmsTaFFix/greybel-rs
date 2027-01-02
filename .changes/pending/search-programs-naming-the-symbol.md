---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
---

Definitions, references and renames analyze only the programs that can use the name.

In a project where hundreds of test files import the same modules, each of these requests analyzed every test. A program is now skipped when none of the files that only it runs contains the name or can give a use of it its type. The programs that are left are analyzed at the same time, up to 16 of them.
