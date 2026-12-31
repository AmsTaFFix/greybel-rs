---
rs/greybel-lsp: patch
rs/greybel-cli: patch
ts/greybel-vs: patch
---

- In VS Code, a build that creates many files no longer starts one file search per file: the language server sends each batch of created paths to the editor in one request, at most one at a time, and the editor searches only the paths that are folders, in one search per 50 folders. Paths in excluded folders or a project's build output are skipped.
- The toolchain's `greybel-lsp` checks each batch of created paths once and skips paths in excluded folders or a project's build output.
