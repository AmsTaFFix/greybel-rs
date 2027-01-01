---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

- `textDocument/prepareTypeHierarchy`, `typeHierarchy/supertypes` and `typeHierarchy/subtypes` answer for a class or a declared type: `prepareTypeHierarchy` resolves the item at a position the same way `implementation` does, and `supertypes`/`subtypes` give the base class or `@extends` type, and the classes or types that directly extend it, leaving further steps to the editor's own repeated calls.
