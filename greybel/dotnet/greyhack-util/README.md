# greyhack-util

Extracts Grey Hack's RPC contracts, world data and terminal text assets, and
generates `protocols/greyhack`. Contract and asset outputs are bundles with a
`fingerprint.json` recording the game version and SHA-256 of each unpacked file.

## Commands

Requires the .NET 10 SDK and an installed game. `GREY_HACK_PATH` names its
folder; `GREY_HACK_MANAGED_PATH` can name `Managed` directly, and
`GREY_HACK_DATA` can name `Grey Hack_Data` or macOS's `Contents/Resources/Data`.

From `greybel/dotnet`:

```sh
make extract     # greybel/contracts/game.bundle
make generate    # protocols/greyhack/model.protocol, then `typeport commit`
make contracts   # extract + generate
make assets      # bundles of assets/rs/greyhack-world-assets and greyhack-text-mesh-assets
make test
```

Downloads are cached in `target/greyhack-util`. For custom paths, run
`dotnet run --project src -- --help` from this folder.

## Contract extraction

`extract` writes `game.bundle` (containing `game.json`) and its fingerprint. The
game's messages are `NetworkMessages.RpcMessage` JSON: a numeric `method` and
positional `params`.

- `fieldTypes` catalogs the CLR types passed to `RpcMessage.GetParam<T>()`.
- `server` and `client` list the `IdServer` and `IdClient` messages. Layouts
  come from the ordered `GetParam<T>()` calls in
  `PlayerServer`/`PlayerClient.ProcessReceivedData` and the login receiver;
  names come from the handler's parameters or locals. The receiver decides
  order and types.
- `senders` supplies layouts when a receiver has none, from the positional
  arguments of `MessageServer`/`MessageClient` constructors. Conditional or
  inconsistent layouts give a warning and no layout.
- `optional` marks a conditionally read trailing parameter. A conditional read
  before a required parameter is rejected, since omitting it would be
  ambiguous.

Messages with no usable layout, currently `AdminAction` and
`DebugKickServerRpc`, are omitted from the generated protocol.

At most one field is tagged `window` (later `@pid`): an integer PID, an integer
list or a compressed JSON PID list. Extraction looks for a value passed to
`PlayerClientMethods.GetVentana`, then for a field every sender fills with a
window PID, then for a field the server reuses as the reply window. Ambiguous
matches give a warning and no tag. Plugin messages declare their window fields
in `extension.json`.

## Protocol generation

`generate` merges `game.bundle` with the hand-written `extension.json` (a
`fieldTypes` key in both fails), validates IDs and names per direction, and
writes one duplex protocol: server-bound game messages under provider
`MessageHook`, client-bound ones under client `Greybel`, all notifications, with
a 16 MiB limit. Metadata tags carry the game mapping for the proxy and Rust
client:

- `game_version`, `game_message_id`, `plugin_message_id`;
- `game_param_type`: the CLR type of each positional parameter;
- `game_param_optional`: an absent trailing parameter, distinct from null;
- `pid` and `game_field_name`: window routing and struct JSON.

Then regenerate the bindings from the repository root with `typeport generate`.

Duplex message IDs are positions in their role blocks. An addition-only minor
version preserves the previous order and appends; removed messages or other
incompatible changes fail generation and need a new major, which
`typeport commit` records.

See the [contracts README](../../contracts/README.md) and the
[message format](../../../docs/greyhack-integration.md#message-proxy-and-message-format).

## Asset extraction

`assets` reads serialized game files with AssetsTools.NET. Engine types use a
class package from the Unity version's AssetRipper type-tree dump, downloaded
at a pinned commit and checked against its SHA-256, so a new Unity version needs
a new pinned dump and hash. MonoBehaviour types come from the game's `Managed`
assemblies.

- **World bundle:** command scripts, shuffled word lists, English texts, base
  filesystem and service configuration, SSH scripts and the default website.
- **Text-mesh bundle:** terminal TextMesh Pro layout and theme settings,
  fallback fonts, font atlases as alpha bytes, sprite RGBA data and the original
  font files. Publisher font downloads are checked against pinned SHA-256
  hashes.
- **Script window (`script-window.json`, in the text-mesh bundle):** the
  `ScriptWindow` dialog and its 11 widget prefabs as a node tree of rect
  transforms and component settings, the canvas scaler, default-theme colours,
  sprite measurements and font metrics. No sprite, texture or game font is
  copied; Rubik comes from its publisher.

The [asset-bundle library](../../../assets/dotnet/README.md) defines the bundle
and fingerprint format. After a game update, review the fingerprints to see
which content changed without committing game text in clear.
