---
rs/greybel-core: minor
ts/greybel-api-reference-web: patch
---

- A constructor assigns its class's instance fields right after its `super.constructor(...)` statement, so a subclass's field replaces the base's field of the same name in builds, the simulator and Grey Hack.
- In a class with instance fields, a `super.constructor` call inside an `if` or a loop, or a second call, is an error.
