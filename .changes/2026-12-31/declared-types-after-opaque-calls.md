---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
---

Unknown members of a declared type are reported again after a call of an unknown function.

One value of the type passed to a function the analyzer doesn't know, such as a callback parameter, turned the check off for the type in the whole program. A map without a declared type still counts as open after such a call, since the function may add keys.
