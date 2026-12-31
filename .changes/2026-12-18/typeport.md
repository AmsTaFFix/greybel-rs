---
rs/greybel-cli: patch
rs/greybel-editor-service: patch
ts/greybel-vs: patch
ts/greybel-editor-web: patch
dotnet/GreyHackMessageHook: patch
dotnet/GreyHackMessageHookProxy: patch
dotnet/GreyHackTestSupport: patch
ts/greyhack-world-operations: patch
duplex/language-server: none
duplex/workbench: none
duplex/world-host: none
---

- Each editor starts programs from its own release range. An `io` compatibility change starts a new range, so editors never start programs with an incompatible `io` major.
