# Testing against Grey Hack and the message proxy

The harness has three entry points:

- `greyhack-test-support game`: an isolated, headless game copy with the message hook and test-support plugin.
- `greyhack-test-support proxy`: the message proxy without the game, using standard input/output as the game side.
- `greyhack-test-support-client`: the Rust client for the test-only fixture, setup, query, and script protocol.

For hook installation in your own game, see [Grey Hack integration](greyhack-integration.md).

## Prerequisites

- Windows, macOS, or Linux for the game runner. On Parallels, `cargo vm test windows game` uses `GREY_HACK_PATH` from `vm.local.toml`; see [`tools/vm`](../tools/vm/README.md).
- Grey Hack in a Steam library, with Steam running and logged in.
- The .NET 10 SDK, Rust, and `cargo-nextest`.
- Network access on the first run to download the pinned BepInEx release.

Set `GREY_HACK_PATH` to the game folder. The .NET tool can discover it through Steam, but plugin builds require `GREY_HACK_PATH` or `GREY_HACK_MANAGED_PATH`. BepInEx 5 is the default; use `BEPINEX=6` for Rust game tests or `--bepinex 6` for the .NET tool. BepInEx 6 uses Rosetta on Apple Silicon.

Run repository suites from the root or focused suites from `greybel/rs`:

```sh
make test-game

cargo nextest run -p greyhack-message-hook-client --features game
cargo nextest run -p greyhack-test-support-client --features game
cargo nextest run -p greyhack-test-support-client --features game --test main parity_
cargo nextest run -p greybel-runtime --features game-tests -E 'test(/^game::/)' -j 1
BEPINEX=6 cargo nextest run -p greyhack-message-hook-client --features game
```

## Headless .NET game runner

From `greybel/dotnet/greyhack-test-support`:

```sh
dotnet run --project src -- game run [--bepinex 5|6] [--port N] [--test-port N] [--work-folder D] [--timeout S] [--display none|offscreen|window] [--features ...]
dotnet run --project src -- game start [--bepinex 5|6] [--port N] [--test-port N] [--work-folder D] [--timeout S] [--display none|offscreen|window] [--idle-timeout S]
dotnet run --project src -- game stop [--bepinex 5|6] [--work-folder D]
```

`--display` selects `none` (default, no graphics device), `offscreen` (a graphics device without a window, required for captures), or `window` (1280×800). Port 0 selects a free port. The default work folder is `target/greyhack-game-<major>` and the startup timeout is 120 seconds.

The runner locks the work folder, clones the installed game, and installs BepInEx plus Debug builds of both plugins. The clone has separate configuration and a single-player database; the installation is not modified. It also selects a free single-player server port so clones can run concurrently.

After the desktop boots and both listeners accept connections, stdout prints one JSON line:

```json
{"port":43123,"testPort":43124,"log":"/path/to/player.log"}
```

`port` serves `protocols/greyhack`; `testPort` serves `protocols/greyhack-test-support`. `game run` exits when stdin closes, SIGINT/SIGTERM arrives, or the game exits. Diagnostics and failure log tails go to stderr. `schemas/game-session` declares the connection and session records.

Capture suites include:

- `game::parity`: compares game and simulator terminal layouts, writing differing images and overlays to `target/game-parity/`.
- `game::script_window`: records fixtures under `target/game-parity/script-window/` for the window renderer.
- `game::images`: checks game screenshots and per-batch frames.

Use `offscreen` or `window` for these tests; a null graphics device cannot produce game images.

### Shared sessions and test concurrency

`game start` starts or reuses one detached session per work folder and prints the same connection JSON. `headless.json` records the host process, connection, and plugin source hash. `game stop` stops that folder's session. A later `game start` replaces the session when its plugins changed. Idle sessions stop after 15 minutes unless `--idle-timeout` overrides it. Only `game run` accepts `--features`; shared sessions use the default features.

Session endings are recorded in `headless-exit.json`, including the reason, game exit code, and `player.log` tail. On macOS and Linux, exit code 128 + N means signal N. A detached host survives its launching terminal closing.

The Rust `greybel-test-support::game::Game` harness uses shared sessions by default. It maintains up to `GREYHACK_TEST_COPIES` copies (default 4), named `greyhack-game-<major>-<n>` or `greyhack-game-<major>-offscreen-<n>`. A cross-process `test.lock` gives each test exclusive use of a copy, so nextest's `game` group can run four tests concurrently without sharing a live world.

Call `setup_player()` before other test operations. It restores tracked changes, recreates the player computer, and installs the deterministic fixture. It does not replace the per-copy lock.

Set `GREYHACK_TEST_REUSE=0` for an isolated `game run` child per test or `GREYHACK_TEST_COPIES=1` to reduce resource use. Stop a manually created session with its work folder:

```sh
dotnet run --project src -- game stop --bepinex 5 --work-folder /path/to/greyhack-game-5-0
```

## Proxy bridge without Grey Hack

From `greybel/dotnet/greyhack-test-support`:

```sh
dotnet run --project src -- proxy [--port N]
```

The first stdout line is `{"port":N}`. Each client message to the game becomes one JSON output line; each JSON input line is broadcast to every client. Logs go to stderr, and closing stdin stops the bridge.

Messages use `{"method":ID,"params":[...]}` with positional parameters, not `ID`/`strValues`. Generated protocol metadata supplies IDs and parameter types. Run the Rust integration suite from `greybel/rs`:

```sh
cargo nextest run -p greyhack-message-hook-client --features dotnet
```

See the [proxy README](../greybel/dotnet/greyhack-message-hook-proxy/README.md) and [message format overview](greyhack-integration.md#message-proxy-and-message-format).

## Rust test-support client

Connect `TestClient` to `testPort`, not the message-hook `port`:

```rust
use greyhack_test_support_client::{TestClient, TestClientOptions};

# async fn example(test_port: u16) -> Result<(), Box<dyn std::error::Error>> {
let client = TestClient::connect(TestClientOptions::with_port(test_port)).await?;
let player = client.setup_player().await?;
let path = format!("/home/{}/example.txt", player.user);

client.write_file(&path, "hello").await?;
let state = client.file_state(&path).await?;
assert!(state.exists);
assert_eq!(state.content, "hello");

let execution = client
    .execute("print(\"hello\")", "/project/test.src", "/project", "test")
    .await?;
assert!(!execution.is_failed);

client.shutdown();
# Ok(())
# }
```

Requests use matched IDs, so one connection can await multiple replies. Operations run on Unity's main thread. Plugin exceptions become `TestClientError::Bridge(message)` with the error and stack.

The bridge sets up players and networks, executes scripts with queued or stepwise input, arranges fixtures, and queries game state. Normal message-hook clients use `port`; this second protocol exists only in test clones. See the [Rust client README](../greybel/rs/greyhack-test-support-client/README.md) for its API.

## Troubleshooting

- **No game found:** set `GREY_HACK_PATH` to the folder containing the executable and data, not to `Assembly-CSharp.dll`.
- **Startup timeout or early exit:** check Steam and the `log` path or stderr tail; increase `--timeout` on a slow machine.
- **Busy work folder:** stop its `game run` process or shared session, or select another folder.
- **BepInEx 6 fails on Apple Silicon:** install Rosetta and retain the launcher's x86_64 preference, or use BepInEx 5.
- **Tests interfere:** use `setup_player()` and separate locked copies for concurrent tests.
- **Proxy JSON is rejected:** verify `method`, positional `params`, CLR types, and direction. Plugin and game IDs have distinct meanings; game IDs are direction-specific.
