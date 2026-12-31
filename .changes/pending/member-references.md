---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
---

References and renames find more uses of a member.

They now include members of an object that a call creates, and uses in a function called with objects of more than eight types. A property declared in a `type` block no longer loses its type when a program writes a value of unknown type to it. Renaming a member no longer renames a variable that has its name as a value, as in `map[key] = 1`.
