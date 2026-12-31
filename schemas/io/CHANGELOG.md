# io

## 1.0 · 2026-12-18

### Patch changes

- - **Upgrade:** terminal output, keyboard input and script windows use `io` 2.0; this release's pages and programs don't connect to 1.x.
  - **Upgrade:** the types of the `io` protocol (`Output`, `Key`, `GuiOp` and the others) are greybel-io's `schema` module, which greybel-io-web's and greyhack-terminal-web's protocols use. greybel-io-web's main and `program` entries export the same classes and enums, so a page and a program in one bundle share them.
