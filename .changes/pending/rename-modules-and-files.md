---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

Renaming a module reaches the files that import it, and moving a file corrects the import paths.

- Renaming the variable that `module.exports = Name` gives away also renames each `#import Name` that repeats the name, its uses there, and a `@type` or `@vtype` of that name in the same file with its uses in annotations. An import under another name stays. References list the same places.
- The language server answers `workspace/willRenameFiles` for files and folders with the edits of `#import`, `#include` and `#inject` paths, in the files that lead to a renamed one and in the renamed ones themselves. `import_code` is left alone, as its path is one in the game.
