---
rs/greybel-type-analyzer: patch
---

References and renames of names that many programs use take a fraction of the time.

A search follows a name through its definitions and aliases, and for each of them it collected the imports, links and possible uses of every program again and waited for one program after another. It now keeps what it found for the whole request and analyzes the programs it needs at the same time.
