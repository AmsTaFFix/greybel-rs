---
rs/greybel-transpiler: patch
---

Builds write the line breaks of `#inject` files so Grey Hack accepts them.

Files inserted with `#inject` follow `build.multilineStrings`, like other strings with line breaks. Their line breaks were written unchanged, which Grey Hack rejects with "missing closing quote".
