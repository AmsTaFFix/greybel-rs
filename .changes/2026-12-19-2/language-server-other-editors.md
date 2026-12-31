---
rs/greybel-type-analyzer: patch
rs/greybel-lsp: patch
rs/greybel-cli: patch
---

- Signature help also shows while the cursor is inside a string argument, such as after `print("Hello`.
- The language server uses the defaults for `initializationOptions` and `greybel` settings that are `null` or `[]`, so Neovim's `init_options = {}` no longer fails the start and `settings = { greybel = {} }` no longer shows a warning.
