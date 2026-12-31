---
rs/greybel-daemon-server: patch
rs/greybel-builder: patch
rs/greybel-runtime: patch
rs/greybel-doctor: patch
rs/greyhack-browser-bridge: patch
---

- The builder, runtime and doctor programs and the browser's renderer end with exit code 101 when they fail with an internal error. The daemon and the browser plugin report the end like any other.
- Text these programs print to standard output appears in their log and doesn't break their connection.
- When the daemon stops, the programs its tasks started stop with it.
