# game-watch

## 2.0 · 2026-12-31

### Major changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

## 1.0 · 2026-12-18

### Patch changes

- - **Game session in the Overview:** while the Overview is visible, VS Code shows the game session's changes as the message hook reports them, through the new `greyhack-game-watch` program and its `game-watch` protocol (`WatchGame`, `GameStateChange`). The daemon runs one service per message-hook port, shared by every VS Code window, and ends it 30 seconds after its last client disconnects. When Grey Hack starts or quits, the Health pane runs its checks again. VS Code for the Web shows no game session.
  - **Session changes from the message hook:** the hook sends `SessionChangeRpc` to every connected tool when the player enters a session or returns to the BIOS, so tools receive the change immediately without polling again. `HookConnection::receive_status` waits for the next status.
  - **Toolchain:** a Greybel version contains `greyhack-game-watch`, which the release archive, `greybel-daemon toolchain install --from` and the store's completeness check include.
