---
ts/greyscript-textmate: patch
---

- The grammar no longer uses variable-length look-behind, so editors with an older regex engine, such as Sublime Text, can load it.
