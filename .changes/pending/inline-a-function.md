---
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
---

Language server clients can replace the calls of a function by its body.

The request `custom/inline-function` takes a position on a function that a file defines as `Name.member = function(...)` and whose body is one `return` of an expression or one call. It answers with the edit: each call becomes the expression with its arguments, in parentheses where the operators need them, the function and the comment directly above are deleted, and `#import` lines are added and removed as the new code needs them. The server refuses, with the place in the way, what could change the program: a function that is handed on as a value, replaced or uses `self`, an argument with an effect that would happen another number of times or at another moment, a name that means something else at the call, a use on a value of unknown type, and a function whose comment alone tells the type of the result.
