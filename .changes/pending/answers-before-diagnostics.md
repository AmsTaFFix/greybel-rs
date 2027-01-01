---
rs/greybel-lsp: patch
---

The language server sends the answer to a request before it computes diagnostics.

The answer waited until every program that runs an open file was analyzed for its diagnostics. In a project where hundreds of test files import the same modules this took minutes.
