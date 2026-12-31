# Grey Hack contracts

Language-neutral descriptions of the game's `NetworkMessages.RpcMessage` JSON
messages and the message hook's extensions. A message has a numeric
`method` and positional `params`; field order and CLR types come primarily from
the receiver's `GetParam<T>()` calls, not the old `strValues`/`Get*` model.

| File | Contents |
|---|---|
| `game.bundle` | Bundled `game.json` |
| `fingerprint.json` | Game version and SHA-256 hashes of the bundle's unpacked files. |
| `extension.json` | Hand-written plugin messages for contexts, deploy sessions, status, terminal capture and profiles; extension IDs start at 1000. |

From `greybel/dotnet`:

```sh
make extract   # Requires GREY_HACK_PATH or GREY_HACK_MANAGED_PATH
make generate  # Writes protocols/greyhack from game.bundle + extension.json
make contracts # Both
```

`model.protocol` is generated: change plugin messages in `extension.json`, never
in the protocol. Besides `name`, `fieldType`, `optional` and `window`, a message
or field takes a `doc` string, written as `///` comments wrapped at 119 columns,
and a field takes a JSON `default` value (`false`, `0`, ...).

A field's `fieldType` is a key of the game's `fieldTypes`. A CLR type the game
doesn't pass, such as `Dictionary<string, int>` (`record<string,int32>`), is
declared in the `fieldTypes` of `extension.json`; a key the game also declares
fails generation.

`make generate` runs `typeport commit` to record the new version.
Only additive changes belong in a minor version; changed or removed messages
require a new major.

See [`greyhack-util`](../dotnet/greyhack-util/README.md) for extraction rules,
the [message format guide](../../docs/greyhack-integration.md#message-proxy-and-message-format),
and [`protocols/greyhack`](../../protocols/greyhack) for generated output.
