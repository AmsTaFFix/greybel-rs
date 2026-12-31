---
dotnet/GreyHackMessageHook: patch
rs/greyhack-behaviour: patch
rs/greyhack-message-hook-client: patch
rs/greyhack-world-operations: patch
rs/greyhack-world-programs: patch
rs/greyhack-world-shell: patch
rs/greyscript-intrinsics: none
---

Greybel supports Grey Hack 0.9.7452.

The simulated world follows two changes to the game's system logs:

- After a shell connects to its own computer, the logs name the address you originally came from. A connection to another computer in the same network now counts as a new hop, even through the network's public address.
- Exiting a terminal logs the address of the computer it was opened from.
