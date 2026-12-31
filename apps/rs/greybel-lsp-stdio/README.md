# greybel-lsp-stdio

`greybel-lsp` is the Greybel language server for editors other than VS Code. It speaks LSP over standard input and
output and reads the project's files from disk itself.

See [Editor setups](../../../ide-setups/README.md) for the Neovim, Emacs and Helix configurations, binary installation
instructions and server settings.

## Command line

| Command | |
|---|---|
| `greybel-lsp --stdio` | Starts the server. `--stdio` is optional. |
| `greybel-lsp --version` | Prints the version. |

`initializationOptions` may set `dialect` to `miniscript`, `greybel` or `greyscript` (the default); every document is
read in this dialect, whatever its language ID. Missing `initializationOptions`, `null` and `[]` select the defaults.
The `greybel` settings section is described in [Editor setups](../../../ide-setups/README.md#settings).
