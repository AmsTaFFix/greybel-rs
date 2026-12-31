---
duplex/game-watch: patch
duplex/greyhack: minor
rs/greyhack-game-watch: minor
rs/greyhack-game-watch-stdio: minor
rs/greyhack-message-hook-client: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: patch
rs/greybel-toolchain: minor
rs/greybel-cli: minor
ts/greybel-vs: patch
---

- **Game session in the Overview:** while the Overview is visible, VS Code shows the game session's changes as the message hook reports them, through the new `greyhack-game-watch` program and its `game-watch` protocol (`WatchGame`, `GameStateChange`). The daemon runs one service per message-hook port, shared by every VS Code window, and ends it 30 seconds after its last client disconnects. When Grey Hack starts or quits, the Health pane runs its checks again. VS Code for the Web shows no game session.
- **Session changes from the message hook:** the hook sends `SessionChangeRpc` to every connected tool when the player enters a session or returns to the BIOS, so tools receive the change immediately without polling again. `HookConnection::receive_status` waits for the next status.
- **Toolchain:** a Greybel version contains `greyhack-game-watch`, which the release archive, `greybel-daemon toolchain install --from` and the store's completeness check include.
