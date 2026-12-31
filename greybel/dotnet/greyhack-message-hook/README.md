# greyhack-message-hook

BepInEx plugin that connects Greybel to Grey Hack. It listens on
`127.0.0.1:7777` by default and provides in-game deployments, builds, script
contexts and debugging over the `protocols/greyhack` duplex protocol. In the
game it adds a tray icon with a panel, an installer window per deploy and a run
monitor ([Greybel's windows in the game](../../../docs/greyhack-integration.md#greybels-windows-in-the-game)),
and the terminal extension behind `greybel:scene`.

Start with the [integration guide](../../../docs/greyhack-integration.md).

## Prerequisites

- .NET 10 SDK to build and test.
- Grey Hack's assemblies from `GREY_HACK_PATH` (game folder) or
  `GREY_HACK_MANAGED_PATH` (its `Managed` folder).
- BepInEx 5 or 6 in the game that loads the plugin.

## Build and install

From `greybel/dotnet`:

```sh
make message-hook             # Both Release builds
make message-hook-bepinex5
make message-hook-bepinex6
make message-hook-debug
make test-message-hook        # Uses the installed game's assemblies
```

Or build one configuration from this folder:

```sh
dotnet build src -c Release-BepInEx5
dotnet test --solution GreyHackMessageHook.slnx
```

| Configuration | Assembly and output below `src/bin/` |
|---|---|
| `Release-BepInEx5`, `Debug-BepInEx5` | `<configuration>/BepInEx5/netstandard2.1/GreyHackMessageHook5.dll` |
| `Release-BepInEx6`, `Debug-BepInEx6` | `<configuration>/BepInEx6/netstandard2.1/GreyHackMessageHook.dll` |

Install with the [setup wizard](../../../apps/rs/greyhack-setup-wizard/README.md),
or copy only the matching DLL to `BepInEx/plugins`. Do not ship a duplicate
Newtonsoft.Json. `General.Port` controls the listener, `General."File Extensions"`
lists supported source extensions (default `src,gs,ms`), and `General.Features`
lists enabled features (default `terminal-extension`).

The game tests use the Rust client and the isolated runner:

```sh
cd ../../rs
cargo nextest run -p greyhack-message-hook-client --features game
BEPINEX=6 cargo nextest run -p greyhack-message-hook-client --features game
```

See [Game testing](../../../docs/game-testing.md).

## Protocol and updates

After a game update, from `greybel/dotnet` and then the repository root:

```sh
make contracts
make message-hook
make test-message-hook

typeport generate
```

The last command regenerates the proxy's C# bindings. Review
`greybel/contracts/fingerprint.json` and `protocols/greyhack`; additions can use
a new minor protocol version, changed or removed messages need a major. The
startup version warning and the reflection and Harmony tests point at game
changes that need code updates. See [`greyhack-util`](../greyhack-util/README.md)
and [`greyhack-message-hook-proxy`](../greyhack-message-hook-proxy/README.md)
for the message format and its conversion.
