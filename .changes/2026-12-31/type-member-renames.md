---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
rs/greybel-mcp: patch
---

Renaming a member of a `type` also renames it in values stored as that type.

Values stored as the type in arguments, list items, map values, properties, results and parameter defaults are now included, along with members linked by `extends` or `implements`. Items added later to a list or map that is stored as that type are included too. The rename also changes the name in the `type` block or in `@property` and `@function` comments, and can start there. Find references lists the same places. Before, the rename changed only some of the uses and the program stopped working.

References and renames now include string keys, as in `line["front"]`, `line.hasIndex("front")` and `line.remove("front")`. A rename no longer removes the quotes around such a key, and can't start on a number key such as `scores[1]`. Renames do not change computed keys such as `line[side + "_box"]`.
