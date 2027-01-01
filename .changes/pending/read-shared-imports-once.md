---
rs/greybel-documents-host-provider: patch
---

Building and running programs read a file that several files import far less often.

To resolve an import, a build or run asks the client for the file's whole content. It forgot that the file exists once it had used the content, so every further import of the file read and sent it again.
