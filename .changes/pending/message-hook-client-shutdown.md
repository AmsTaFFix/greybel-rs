---
rs/greyhack-message-hook-client: patch
---

The message hook client sends its waiting messages before it closes the connection to Grey Hack.

Previously, a message sent right before the close could be lost.
