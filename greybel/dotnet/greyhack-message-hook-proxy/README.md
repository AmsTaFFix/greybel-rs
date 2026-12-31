# greyhack-message-hook-proxy

Game-independent `netstandard2.1` message proxy for the message hook. It has no
Unity, BepInEx or game-assembly dependency; the plugin compiles these sources
and the duplex core into its own assembly. The test-support tool can also run
it with standard streams as a fake game.

See the [integration guide](../../../docs/greyhack-integration.md#message-proxy-and-message-format)
and [proxy test guide](../../../docs/game-testing.md#proxy-bridge-without-grey-hack).

## Behavior and API

`MessageProxy` accepts one duplex provider channel per TCP client on its hub
thread. Messages from clients go to `IGame.Send`; messages passed to
`MessageProxy.Publish` are broadcast to every client.

`RawMessage` is the game's `{"method":ID,"params":[...]}` JSON, and
`Converter` translates it to and from generated protocol messages with `Encode`
and `Decode(raw, sender)`: `Role.Client` decodes a message sent to the game
server, `Role.Provider` one sent to its client. `IsExtension` distinguishes
plugin messages and `GetWindowPids` reads `pid` metadata. The
[message format](../../../docs/greyhack-integration.md#message-proxy-and-message-format)
covers parameters, optionals and nulls; the metadata tags are listed in
[`greyhack-util`](../greyhack-util/README.md#protocol-generation).

Converter construction validates these tags and duplicate IDs per sender so an
invalid protocol fails during plugin startup.

## Build and test

From this folder:

```sh
dotnet build src
```

The end-to-end proxy tests are Rust tests driven by
`greyhack-test-support proxy`:

```sh
cd ../../rs
cargo nextest run -p greyhack-message-hook-client --features dotnet
```

After changing `protocols/greyhack`, regenerate the C# bindings from the
repository root:

```sh
typeport generate cs
```
