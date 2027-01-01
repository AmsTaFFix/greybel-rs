---
rs/greybel-type-analyzer: patch
---

Missing `let`, repeated declarations and assignments to constants are also reported in functions whose calls are inferred one by one.

Each such call gives the variables of the function a second place to live, and the checks skipped every assignment with more than one.
