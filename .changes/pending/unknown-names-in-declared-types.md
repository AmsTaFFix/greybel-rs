---
rs/greybel-type-analyzer: patch
---

Unknown type names in declared types are reported.

`invalid-annotation` covered only `@param` and `@returns` of a function. It now also reports a name that no type has in `@property`, `@extends` and the `@function` members of a `@type` or `@vtype` comment, in `@typedef`, and in `type` statements. Such a name was taken for `any` without a word, so no use of the member was checked.
