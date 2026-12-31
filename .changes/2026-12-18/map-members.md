---
rs/meta-utils: major
rs/greybel-type-analyzer: minor
rs/greybel-api-reference: patch
---

- API signature types can be unions, written as a list such as `["string", "null"]` or as `string|null`; `TypeMeta::name` returns `None` for a union.
- A member of a typed map that isn't a `map` method has the map's value type, as at runtime: `counts.apples` on a `map<string,number>` is a `number`.
