---
rs/greybel-type-analyzer: minor
---

Possible references include a member's name passed in a call with its map.

In `replace(Log, "read", @fake)` the function may use `"read"` as a key of `Log`. A rename of `Log.read` now offers the string as a possible use instead of leaving it out without a word.
