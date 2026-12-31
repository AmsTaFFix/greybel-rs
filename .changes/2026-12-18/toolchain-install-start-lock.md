---
rs/greybel-daemon-server: patch
rs/greybel-daemon-client: patch
rs/greybel-daemon: patch
---

- `greybel-daemon toolchain install --from` acquires the start lock of each daemon before stopping it and releases the lock after replacing the programs. A client that restarts the daemon during installation, such as an open VS Code window or a `greybel` command, waits for the lock and starts the installed programs, so installing a development toolchain doesn't race a start from an open window.
