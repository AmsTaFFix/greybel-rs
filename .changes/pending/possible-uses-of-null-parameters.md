---
rs/greybel-type-analyzer: patch
---

Possible references include uses on parameters with the default `null` and on function results.

`row.read` with `function(row = null)` was neither a reference nor a possible one, and neither was `f.read` when `f` returns a value of unknown type, so a rename didn't mention them.
