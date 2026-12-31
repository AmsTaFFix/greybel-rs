# io

## 2.0 · 2026-12-31

### Major changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

## 1.0 · 2026-12-18

### Patch changes

- - **Upgrade:** terminal output, keyboard input and script windows use `io` 2.0; this release's pages and programs don't connect to 1.x.
  - **Upgrade:** the types of the `io` protocol (`Output`, `Key`, `GuiOp` and the others) are greybel-io's `schema` module, which greybel-io-web's and greyhack-terminal-web's protocols use. greybel-io-web's main and `program` entries export the same classes and enums, so a page and a program in one bundle share them.
