---
ts/greybel-vs: patch
---

- In VS Code, settings synchronization and watch builds read `greybel.json` again 300 ms after a failed read, and warn only if that read fails too, so Git or an editor that truncates the file before writing it no longer shows an "is invalid" warning for a file that is valid.
