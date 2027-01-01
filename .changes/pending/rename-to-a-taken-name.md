---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: patch
rs/greybel-mcp: patch
---

Renaming to a name that is already taken is refused.

Before, renaming `total` to `count` in a function with the parameter `count`, or `Log.read` to `Log.write` when `Log` has both, merged the two. The refusal names the place of the other definition.
