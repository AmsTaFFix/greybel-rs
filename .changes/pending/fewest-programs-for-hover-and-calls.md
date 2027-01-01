---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

- Hover, completion, `completionItem/resolve`, signature help and inlay hints analyze the fewest programs that keep
  their answer as good: one program that runs the file, and the others as well only when the file leaves a variable
  unresolved on its own. They used to analyze every program that runs the file, which in a large project could mean
  minutes and gigabytes for a single hover.
