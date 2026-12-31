# greybel-rs

Greybel is a toolchain for [MiniScript](https://miniscript.org/) and GreyScript, the scripting language of [Grey Hack](https://greyhackgame.com): parser, transpiler, bundler, interpreter, type analyzer, language server and debugger.

- **`greybel` CLI:** build, import, execute and debug scripts; start a REPL, web editor or MCP server.
- **VS Code extension:** highlighting, diagnostics, completion, hover documentation, formatting, builds and debugging.
- **Language server:** GreyScript and MiniScript editing for LSP-compatible editors.
- **Web tools:** a [browser editor](https://editor.greyscript.org) and the [GreyScript API reference](https://documentation.greyscript.org).
- **Grey Hack integration:** import and run scripts in the game through the message hook, installed by a setup wizard.

For a complete project, see [Doom](examples/doom): Freedoom's first map with its art as a first-person Grey Hack game, drawn by the terminal extension or as rich text, with an options window, a save file and test cases.

## Install the CLI

On macOS or Linux, run:

```sh
curl -fsSL https://raw.githubusercontent.com/ayecue/greybel-rs/main/install.sh | sh
```

It downloads the newest release, verifies its SHA-256, installs `greybel` into `~/.local/bin` and its programs into the toolchain store; `sh -s -- --dir DIR --version VERSION` selects another folder or release, and running it again upgrades.

Or download a platform archive from [GitHub Releases](https://github.com/ayecue/greybel-rs/releases), or build from source as the [CLI guide](docs/cli.md#installation) shows. Coming from greybel 0.2.0 or Greybel VS 3.1.0? See [Upgrading](docs/upgrading.md).

```sh
greybel build path/to/script.src    # build a script and its dependencies
greybel execute path/to/script.src  # run it in the local mock environment
greybel repl                        # interactive session
greybel --help                      # all commands
```

![The Doom example in a terminal, run with greybel execute](apps/rs/greybel-cli/assets/execute.png)

The [CLI guide](docs/cli.md) covers projects, output modes, imports, installers, debugging and in-game execution.

## Editor setup

Install [Greybel from the VS Code Marketplace](https://marketplace.visualstudio.com/items?itemName=ayecue.greybel-vs) or [Open VSX](https://open-vsx.org/extension/ayecue/greybel-vs); see the [VS Code guide](docs/vscode.md).

For Neovim, Emacs or Helix, use [Editor setups](ide-setups/README.md), which also covers installing and configuring `greybel-lsp`. Other LSP clients run `greybel-lsp --stdio`.

## Grey Hack integration

The message hook enables in-game imports, builds, execution and debugging; the setup wizard installs BepInEx and the plugin. Local execution needs neither Grey Hack nor the plugin. See [Grey Hack integration](docs/greyhack-integration.md).

## Repository layout

Each language workspace builds on its own; see [Architecture](docs/architecture.md) for components and dependency boundaries.

| Folder | Contents |
|---|---|
| [`apps/`](apps) | CLI and server binaries, VS Code extension, web applications, and setup wizard. |
| [`greybel/`](greybel) | Language libraries, runtimes, intrinsics, editor services, and Grey Hack integrations. |
| [`protocols/`](protocols) | Protocol definitions used by Greybel applications and services. |
| [`text-mesh/`](text-mesh) | TextMesh Pro-compatible parsing, layout, and rendering. |
| [`assets/`](assets) | Asset-bundle support and embedded assets. |
| [`mono/`](mono) | Grey Hack-compatible Mono number, string, collection, random, and regex behavior. |
| [`common/`](common) | Shared utilities. |
| [`tools/`](tools) | Repository tooling: the VM test runner. |
| [`schemas/`](schemas) | Shared typedef schemas for project settings and protocol payloads. |
| [`examples/`](examples) | Example GreyScript projects, such as the game [Doom](examples/doom). |

## Documentation

- [Upgrading from the previous release](docs/upgrading.md)
- [CLI guide](docs/cli.md)
- [VS Code guide](docs/vscode.md)
- [Grey Hack integration](docs/greyhack-integration.md)
- [Architecture](docs/architecture.md)
- [Contributing](CONTRIBUTING.md)
- [Development](docs/development.md)
- [Testing](docs/testing.md)
- [Headless game testing](docs/game-testing.md)
- [CI and releases](docs/ci.md)
- [GreyScript emulation](greybel/rs/greyscript-intrinsics/README.md)
- [Protocol definitions](protocols/README.md)
- [typeport](https://github.com/ayecue/typeport): protocols, schemas, duplex and the code generators
- [reman](https://github.com/ayecue/reman): the task and release manager

## Development

Install Rust, Node.js with pnpm, and the .NET SDK for the components you work on, then:

```sh
make install-tools
make install
make lint
make test
```

`make help` lists the other targets. See [Development](docs/development.md) and [Testing](docs/testing.md).

## License

MIT
