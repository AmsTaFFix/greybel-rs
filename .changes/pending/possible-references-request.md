---
rs/greybel-lsp: minor
---

Language server clients can ask for possible references apart from the references.

The request `custom/possible-references` lists the uses of a member's name on receivers of unknown type. `textDocument/references` leaves them out for clients with the experimental capability `possibleReferences`; for other clients it still lists them among the references.
