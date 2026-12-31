# greyhack-test-support

.NET command-line harness for automated Grey Hack tests: isolated headless game
sessions, and the message-hook proxy with standard streams as the game. Rust's
`greybel-test-support::game` uses it for the `game` and `dotnet` test features.

[Game testing](../../../docs/game-testing.md) covers prerequisites, session
sharing, test concurrency and troubleshooting.

## Commands

From this folder:

```sh
dotnet run --project src -- game run [--bepinex 5|6] [--port N] [--test-port N] [--work-folder D] [--timeout S] [--display none|offscreen|window] [--features NAME...]
dotnet run --project src -- game start [--bepinex 5|6] [--port N] [--test-port N] [--work-folder D] [--timeout S] [--display none|offscreen|window] [--idle-timeout S]
dotnet run --project src -- game stop [--bepinex 5|6] [--work-folder D]
dotnet run --project src -- proxy [--port N]
dotnet test --project tests
```

- Port 0 picks a free port. The startup timeout defaults to 120 seconds, the
  shared-session idle timeout to 15 minutes.
- `--features` takes names as greyhack-setup's `--features` does; `--features`
  alone enables none.
- `game host` is the internal host of a detached session.

The runner installs BepInEx and Debug builds of the message hook and the
test-support plugin only into a clone of the game; the installed game's plugins,
configuration and world are not touched. Once the desktop has booted, it prints
one JSON line (`GameConnection` in `schemas/game-session`):

```json
{"port":N,"testPort":N,"log":"/path/to/player.log"}
```

`proxy` prints `{"port":N}` (`ProxyConnection`) and then bridges game JSON over
stdin and stdout; see the
[proxy README](../greyhack-message-hook-proxy/README.md).

## Test-only bridge

`port` serves the message-hook protocol; `testPort` serves the standalone
`protocols/greyhack-test-support` protocol for fixtures, setup, queries and
scripts.

Each request ID is repeated by one `ReplyRpc` on the same connection.
Operations run on Unity's main thread and player setups are serialized.
Failures return `Reply.TestFailure` with the exception and stack (in Rust,
`TestClientError::Bridge`); fixture successes without a value return
`Reply.Application`.

The bridge provides:

- player replacement with tracked world restoration and network joining;
- script execution, queued or stepwise input and paired contexts;
- networks, libraries, routers, firewalls, accounts, economy, NPCs, clocks,
  traffic, appliances and player files;
- typed player, file and full-network state queries;
- Greybel's tray icon, tray panel and windows: their state, presses of their
  jobs and buttons, and captures of the screen, the tray or one window, also
  during an animation;
- the game's built-in themes, applied without saving; the next `setup_player`
  restores the previous theme.

`setup_player` recreates the player computer with deterministic hardware and
credentials. It resets state but is not a lock: each test still needs exclusive
use of its game copy.

Use [`greyhack-test-support-client`](../../rs/greyhack-test-support-client/README.md)
for the typed Rust API.
