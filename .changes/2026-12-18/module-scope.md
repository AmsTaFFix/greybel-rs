---
rs/greybel-type-analyzer: minor
rs/greybel-project: minor
ts/greybel-project: minor
ts/greybel-vs: patch
rs/greybel-mcp: patch
ts/greybel-api-reference-web: patch
---

- **`module-top-level-read`:** a module loaded with `#import` runs inside a function, so its top-level names are locals of that function and a function nested two or more levels below cannot read them (Grey Hack reports `Undefined Identifier`). The analyzer reports such a read as an error in imported files instead of `Cannot find` and suggests passing the value on or assigning it to `globals`; a file that nobody imports has main-file behaviour.
- **`module-global-read`:** when the entry file assigns a global of the same name, the read finds that global and works, and the analyzer reports a warning instead: the read breaks when the entry file no longer assigns the name or assigns something else to it.
- **`unreachable-local`:** reading a local of a function two or more levels up, which fails in Grey Hack, is an error with its own code and message instead of `Cannot find`: `"count" is a local of "make_counter"; a function sees its own locals, the locals of the function that defined it and globals.`
- The three codes are accepted by `greybel.json`'s `diagnostics` and the VS Code setting. The guide's modules chapter explains the rule with an example, and the `greyscript-coder` skill names it.
