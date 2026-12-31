---
rs/greybel-type-analyzer: patch
---

- A call to a function that mutates a list or map of an outer scope (`push`, `insert`, index assignment) widens that variable's type after the call, as the same mutation at the top level does. `queue = []` followed by a call that pushes onto `queue` no longer reports `Cannot index a value of type null.` on a value popped after the call. Before any call to such a function, the empty list retains its type.
