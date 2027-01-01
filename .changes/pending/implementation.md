---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

- `textDocument/implementation` on a class or a declared type (`type`, `@type` or `@vtype` with `@extends`) lists every class or type that extends it, also indirectly; on a method, it lists only the overrides in its descendants, not a non-overriding descendant's unrelated definition. The same position, whether the declaration or a use of its name (in `extends`, `@extends`, `as` or a `type` statement), gives the same list.
