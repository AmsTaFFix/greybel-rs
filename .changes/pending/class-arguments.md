---
rs/greybel-type-analyzer: minor
---

An argument of another declared type is reported.

`call-signature-mismatch` accepted any map where a `@type` or `@vtype` was expected. It now reports an argument of a declared type that neither extends the expected one nor has all its required members. `type-mismatch` does the same for the bound of a `@template`. A plain map, a type without an optional member and a type whose parent is unknown are accepted as before.
