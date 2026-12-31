---
rs/greybel-type-analyzer: minor
rs/greybel-project: minor
ts/greybel-project: minor
schema/greybel: patch
ts/greybel-api-reference-web: patch
ts/greybel-vs: patch
---

- A file sees the types (`type` statements, `@type`, `@vtype`, `@typedef`, enums and classes) declared in it, in the files it `#include`s or that include it, and in its `#import`, `import_code` and `#include type` targets and theirs, transitively; types of other files of the program no longer resolve there. Types of Greybel's internal library modules stay inside the library.
- `class Dog` and `export class Dog` declare the type `Dog` for annotations and `implements`, also in files that import the class's file without binding the class; hovers name a class and its instances `Dog` instead of `map`. A class without a name (`x = class`) declares no type.
- `typeof(x) == "Dog"` narrows `x` to instances of every class named `Dog` in the program, and `typeof(x) == "map"` no longer counts an instance made by `create` as a map; an instance made with `new Dog` may or may not have a `classID`, so both tests retain it. A `typeof` comparison with a name that two or more classes have is an `ambiguous-typeof` warning, such as `typeof can't tell Camera (camera.src) from Camera (greybel:scene).`
- `switch` cases narrow the subject like the matching `if` chain: in `switch typeof(x)` a case such as `"Camera"`, `"shell"` or `"string"` narrows `x`, `switch m.kind` and `switch @m["kind"]` narrow that member, a case with several values narrows to their union, and the `else` and the code after the switch get what no case matched.
- `typeof` tests combine with `and`, `or`, `not` and `!=`, also across class names and basic type names: `typeof(w) == "Level" or typeof(w) == "number"` narrows `w` to `Level` or `number`, and after `!= "Camera"` and `!= "Level"` neither class remains. A test of a name no type has, such as `typeof(x) == "pcomputer"` on a `debugLibrary.payload` result, retains maps in both branches, since a map can have any `classID`.
- A type declared in a file, in the files it includes or that include it, or in its `#include type` targets takes precedence over an imported type of the same name, so a file that imports `greybel:scene` can declare its own `Camera` or `Level` class; values of the library's class retain their type, and hovers name a type of another file with its file when the file sees another type of that name, such as `Camera (greybel:scene)`.
- A type name declared twice at that level where one file sees both declarations, or named like an API type such as `string` or `shell`, is a `duplicate-declaration` error at each declaration, naming the other one's file and line; two different declarations that a file only imports are an error where the file uses the name in an annotation.
- Go to definition on a type name in an annotation or doc comment opens its declaration, and type-name completion in doc comments lists only the types the file sees, now with aliases, enums and classes.
