---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

Language server clients can move a member of a module to another module.

The request `custom/move-member` takes a position on a member that a file defines as `Name.member = value` and the `targetUri` of another module, and answers with the edit: the statement with the comment directly above goes to the end of the target (to its start if the target can use the member while it loads), each use gets the new module name, and `#import` lines are added where the edit needs them and removed where nothing uses them any more, annotations included. The server refuses, with the place in the way, if the target has the member already, a use stands on a value of unknown type or doesn't name the module, the member uses `self` or `super`, or modules would import each other in a circle. What the imports and the written uses already show is refused at once, before the programs are analyzed.
