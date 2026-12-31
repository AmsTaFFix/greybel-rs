---
dotnet/GreyHackMessageHook: patch
---

- The message hook listens for Grey Hack's reply before it sends a request, so a quick reply no longer makes a build, import or asset sync fail with `Timeout waiting for open window candidate`.
