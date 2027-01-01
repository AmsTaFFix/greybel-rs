---
rs/greybel-type-analyzer: patch
---

An analysis takes a few percent less time.

It looked up the class chain of a value at every member access to find optional, readonly and private members, even if no such member has the name, and searched for import cycles between all files instead of those that can be part of one.
