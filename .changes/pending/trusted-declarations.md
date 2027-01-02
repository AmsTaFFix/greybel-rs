---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

A function or property with complete declared types keeps them, whatever a test puts in its place.

A function counts if its declaration gives the type of each parameter and of the result, if it returns one, and none of them contains `any`: no `any` or `unknown`, no `list` or `map` without types of its items, no `function` without a signature, no type parameter and no unknown name. When a program assigns another function to its member, as a test does with a fake:

- A call gives the declared result. It was the union with the result of the fake, so a module showed `string or null` because one test returned `null`.
- The parameters and the `self` of the fake get the declared types if it has none of its own, so its body has hovers, completion and checks. A member that the declared type of such a parameter lacks is `any`.

A property of a `@type` comment or `type` statement with such a type keeps it when a value is assigned. `@property {Session} session` no longer becomes `Session or null` through `ctx.session = find_session`.

What a value has beyond the declared type is not lost: an object with a member that the declared type lacks or in the place of an API type such as `computer`, and a function that a property holds. The type still includes such a value, so searches find its members. The same goes for a value of another kind than the property, such as a string for a `list<string>`, as then the declaration is wrong.

There is no setting: a declaration with a gap has no effect here, and a project without declarations gets the same answers as before. On a project of 562 programs with declarations, the analysis of all programs takes up to 5% less time.
