---
rs/greybel-type-analyzer: patch
---

References and rename find the members that a function reads through a parameter with a type in `@param`.

The parameter kept its written type, such as `map`, so nothing led from `row.id` in the function to the `id` of the map that a call passes.
