---
rs/greybel-type-analyzer: patch
ts/greybel-vs: patch
---

Type hints and completion show only named variables; the Overview shows full profile numbers.

- `[name, value] = ...` no longer has a type hint before its opening bracket.
- Completion and **Change to "..."** no longer offer the variables the parser adds for destructuring assignments, `for` loops over a pattern and `switch`, such as `__d0`.
- **Overview → Profiler** sizes its columns to their numbers instead of cutting them off, and scrolls when the sidebar is too narrow for them.
- **Overview → Project → Create launch configurations** has an icon.
