# Grey Hack integration

Greybel connects to Grey Hack through the `greyhack-message-hook` BepInEx plugin. Builds and imports work in single-player and multiplayer; running and debugging programs require single-player.

For automated game sessions, see [Game testing](game-testing.md).

## Prerequisites

- Grey Hack installed through Steam.
- VS Code with Greybel VS, the `greybel` CLI, or `greyhack-setup` from a setup-wizard release.

Setup searches `--game`, then `GREY_HACK_PATH`, then Steam libraries containing app 605230. The game folder contains `Grey Hack.app`, `Grey Hack.exe`, or the Linux executable and its data folder.

## Set up

`greybel doctor` checks Greybel and the game without changing them. `greybel doctor --fix` applies available fixes after confirmation, installing BepInEx 5, the matching message hook, the `terminal-extension` feature, and default port 7777 when needed. VS Code's **Health** pane and the MCP `doctor`/`doctor_fix` tools expose the same checks. See [the CLI](cli.md#doctor).

For interactive setup:

- **VS Code:** run **Greybel: Set up Grey Hack**, review the selected BepInEx, hook, port, and features, then choose **Apply...**. A port change also updates `greybel.createIngame.port`. The page loads Preact from `cdn.jsdelivr.net`.
- **Window:** open `greyhack-setup` (`Grey Hack Setup.app` on macOS) or run `make setup-wizard` in this repository. Review its game and Greybel fixes before applying them.
- **Command line:** use `greybel game` or `greyhack-setup`:

```sh
greybel game status
greybel game bepinex install --bepinex 5
greybel game bepinex install --zip BepInEx_macos_universal_5.4.23.6.zip
greybel game hook install
greybel game configure --port 7777
greybel game configure --features terminal-extension
greybel game configure --features
```

`configure --features` without a value disables all features. `hook install` selects the hook released with the tool; `--release latest`, `--release <tag>`, or `--assembly <file>` selects another source. `status` reports the installed version.

A hook of another version than this Greybel's but with a compatible protocol connects, and runs, builds and imports continue with a warning. A hook with an incompatible protocol is refused. In both cases `greybel game hook install` (or **Set up Grey Hack**) installs this release's hook. Downloads require terminal confirmation unless `--yes` is supplied. `--json` writes progress, status, completion, and error objects described by [schemas/greyhack-setup/model.schema](../schemas/greyhack-setup/model.schema).

`greybel game remove-duplicate-steam-api` removes the macOS `libsteam_api.dylib` duplicate that crashes the game under BepInEx. BepInEx archives are checked against pinned SHA-256 hashes and plugin downloads against GitHub asset digests. Replacing or removing BepInEx does not change `BepInEx/plugins` or `BepInEx/config`.

### Build the plugin yourself

Set `GREY_HACK_PATH` to the game folder or `GREY_HACK_MANAGED_PATH` to its `Managed` folder, then run from `greybel/dotnet`:

```sh
make message-hook             # Release builds for BepInEx 5 and 6
make message-hook-bepinex5   # GreyHackMessageHook5.dll
make message-hook-bepinex6   # GreyHackMessageHook.dll
make message-hook-debug      # Debug builds of both
```

Install with `greybel game hook install --assembly`, or copy the matching DLL into `BepInEx/plugins`. Do not add another `Newtonsoft.Json.dll`; the game supplies it. See the [message-hook README](../greybel/dotnet/greyhack-message-hook/README.md) for output paths and tests.

Setup pins BepInEx 5.4.23.6 and prerelease 6.0.0-be.791. BepInEx 6's macOS build is x64-only, so setup configures its launcher to use Rosetta on Apple Silicon.

## Start the game and connect

Start Grey Hack with BepInEx and enter single player. On macOS and Linux, set Steam's Launch Options to the value printed by `greybel game status` or `greybel doctor`:

```text
"<game folder>/run_bepinex.sh" %command%
```

On Apple Silicon with BepInEx 5, use:

```text
/usr/bin/arch -arm64 /bin/sh "<game folder>/run_bepinex.sh" %command%
```

This runs the game natively instead of through Rosetta. You can also invoke the launcher from the game folder:

```sh
./run_bepinex.sh "Grey Hack.app"       # macOS
./run_bepinex.sh "Grey Hack.x86_64"   # Linux; use the installed executable's name
```

The hook listens on `127.0.0.1` when the BIOS menu starts. Wait for the player desktop before importing, building, or running. Its port is `Port` in `BepInEx/config/GreyHackMessageHook.cfg`; pass the same value to Greybel with `--port`.

## Import, build and run in the game

These commands use the current player's computer:

```sh
# Copy a file or folder tree without transpiling it.
greybel import main.src --ingame-directory /root/project --port 7777

# Build locally and deploy to Grey Hack.
greybel build main.src --create-ingame --ingame-directory /root/project --port 7777

# Compile during deployment, remove deployed sources, and permit runtime import_code.
greybel build main.src --create-ingame --ingame-directory /root/project \
  --auto-compile --allow-import --port 7777

# Build and launch in the live game.
greybel execute main.src --env-type in-game --port 7777

# Supply parameters or use the terminal debugger.
greybel execute main.src --env-type in-game --port 7777 -p first second
greybel execute main.src --env-type in-game --port 7777 --debug --break main.src:10
```

`--create-ingame` also writes local output. Greybel's deploy script writes imports, build files, and run assets as the player through a hidden code editor and terminal, so deployment works in multiplayer. Progress is relayed to Greybel; hook round-trip timings appear in BepInEx's log.

`--auto-compile` applies to in-game deployment. Use `--allow-import` only when the compiled program needs runtime `import_code`. In-game execution supports input, output, breakpoints, stepping, and evaluation. Project defaults and `--profile` apply as they do to local commands.

## Script windows in in-game runs

A program can open a script window with `create_window` (Grey Hack 0.9.7442). The game's window is mirrored into the VS Code tab, CLI browser page, or MCP result instead of appearing on the game desktop. Player events return to the game, which applies its normal window rules. Streaming Mode censors addresses. Programs launched directly by the player use the game's own window.

The hook closes mirrored windows when their program or run ends. On game versions without script windows, it skips this integration and logs missing members.

## Greybel's windows in the game

The hook adds a tray icon whose badge counts active deploys and in-game runs. Its panel shows hook, game, and protocol versions; listen address, connections, and features; and current jobs.

- A deploy opens an installer window with per-step progress and **Cancel**. It closes after success and remains open after failure or cancellation.
- A single-player run opens a monitor with state, elapsed time, and terminal output. **Stop** ends the run; closing the monitor does not.

These client-only windows use the game's theme and controls. They do not exist on the server or other players' clients.

## Message proxy and message format

Each TCP client receives a duplex channel using `protocols/greyhack`:

```text
Greybel -> duplex channel -> MessageProxy -> Converter -> NetworkMessages.RpcMessage -> Grey Hack
Greybel <- broadcast to all channels <- MessageProxy <- Converter <- game notification
```

Client messages go to the current player client or plugin deploy/context handlers. Game notifications are broadcast, so clients correlate events with fields such as `session_id` and `context_id`.

Game JSON has a numeric `method` and ordered `params` array:

```json
{"method":1011,"params":["context-id",1]}
```

It does not use `ID` plus `strValues`/`intValues`. Receiver `GetParam<T>()` calls determine parameter order and CLR types. Optional trailing parameters may be omitted; omitted optional values and explicit nulls both convert to null. Structs are JSON objects with game field names. Game IDs are direction-specific: `Role.Client` sends to the server and `Role.Provider` to the client.

`RawMessage` represents the JSON in .NET; `Converter.Encode` and `Converter.Decode(raw, sender)` convert duplex messages. Contracts and generated protocol code are maintained by [`greyhack-util`](../greybel/dotnet/greyhack-util/README.md). See the [proxy README](../greybel/dotnet/greyhack-message-hook-proxy/README.md) for its API and tests.

## Troubleshooting

| Symptom | Check |
|---|---|
| Connection refused or repeated attempts | Reach the BIOS/single-player menu, confirm BepInEx loaded the hook, and match Greybel's port to `GreyHackMessageHook.cfg`. Only one process can listen on that port. |
| Connected but no player or windows | Enter a game and wait for the desktop. Runs and debugging require single-player. Reconnect after returning to the menu. |
| Plugin missing or fails at startup | Match `GreyHackMessageHook5.dll` to BepInEx 5 and `GreyHackMessageHook.dll` to BepInEx 6. Remove the other major's hook and duplicate Newtonsoft.Json files. Inspect `LogOutput.log`. |
| Game-version or missing-member warning | Re-extract contracts and rebuild against the installed game; run `make test-message-hook`. |
| BepInEx 6 does not start on Apple Silicon | Install it through setup so its launcher uses Rosetta, or use BepInEx 5. |
| Download declined or no terminal | Confirm at the prompt or pass `--yes`; for local files use `bepinex install --zip` or `hook install --assembly`. |

After a game update, run `make contracts` and `make message-hook` in `greybel/dotnet`, then follow the [message-hook README](../greybel/dotnet/greyhack-message-hook/README.md#protocol-and-updates) for C# binding regeneration.
