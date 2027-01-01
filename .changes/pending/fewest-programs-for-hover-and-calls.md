---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

- Hover, completion, `completionItem/resolve`, signature help and inlay hints analyze the fewest programs that keep
  their answer as good: one program that runs the file, and the others as well only when the file leaves a variable
  unresolved on its own. They used to analyze every program that runs the file, which in a large project could mean
  minutes and gigabytes for a single hover.
- `prepareCallHierarchy` and `outgoingCalls` analyze the same programs as hover.
- `incomingCalls` is one search for the references to the function, in the programs that contain its name.
- `incomingCalls` on the item of a member `A.f` lists the callers of `f`. It listed the uses of `A`, because the
  item pointed at the start of `A.f`; its selection range is now the name `f`.
- `incomingCalls` no longer lists definitions, `module.exports` entries and `hasIndex("f")` as calls. `@A.f`, which
  hands the function on, still counts.
- The item of a file, which stands for the code outside functions, has no calls. It gave those of a function at the
  start of the file.
- `incomingCalls` also finds the callers in files that nobody has opened.
- Definitions, references and renames of a function's variable analyze its own file only.
- Code actions fix the diagnostics that the client was shown. For a file without them, they analyze up to eight of its
  programs at the same time instead of all of them one after the other. Diagnostics that the settings turn off no longer
  get a fix.
