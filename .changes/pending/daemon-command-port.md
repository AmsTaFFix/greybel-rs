---
rs/greybel-cli: patch
---

`greybel daemon tasks|kill|stop|update` use the daemon port from `GREYBEL_DAEMON_PORT`.

Without `--port`, these commands ignored the variable and used port 41741. They also accept `--daemon-port`, the option other commands and the "port is used by another program" error name; `--port` still works.
