---
rs/greybel-core: minor
rs/greybel-transpiler: minor
rs/greybel-symbols: minor
rs/greybel-type-analyzer: patch
rs/greybel-library: patch
ts/greyscript-textmate: minor
ts/greybel-api-reference-web: patch
---

- `export class Name` declares a class at the top level of a module and adds it to `module.exports`, in builds, the simulator and the type analyzer.
- `name = class` and `object.key = class`, with optional `extends` and `implements`, declare a class without a name as a statement of its own, and `export name = class` exports it; a class anywhere else is a parse error, and `x = class + 1` still reads a variable named `class`.
- Instances made by `create` or a constructor get a `classID` field with the name of their class, also through `super.constructor`; instances of anonymous classes get none. Grey Hack prints such an instance as its class name and `typeof` returns it. The images of a `scene.ImagePack` and the `screen` of a level or space have it too.
- Every class gets a static `__classID` field and every constructor sets `classID` from it; a class without `extends` and without a constructor gets a generated constructor.
- `classID` and `__classID` are reserved member names in a class body.
- The type analyzer types `classID` of instances as a string and leaves `__classID` out of completions.
- The library modules declare their exported classes with `export class`.
- Editors highlight `export class` and anonymous class headers.
