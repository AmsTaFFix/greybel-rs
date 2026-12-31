# Architecture

Greybel has independent Rust, TypeScript, and .NET workspaces with their own build and test commands. Local path dependencies connect the workspaces. [typeport](https://github.com/ayecue/typeport) supplies the duplex, typedef, and typecast libraries from crates.io, npm, and NuGet.

## Dependency boundaries

Dependencies point from applications toward libraries:

- `apps/` uses the other projects; no library depends on `apps/`.
- `greybel/` uses `text-mesh/`, `assets/`, `mono/`, `common/`, and typeport's packages.
- `assets/` uses `text-mesh/`.

Rust uses Cargo workspace dependencies, TypeScript uses pnpm links, and .NET uses `Directory.Build.props`.

The VS Code extension packages WebAssembly programs and downloads the native toolchain after user approval. Development builds use programs installed as `dev/<branch>` by `make install-toolchain`; see [Development](development.md#development-programs).

## Applications

| Application | Purpose |
|---|---|
| `apps/rs/greybel-cli` | `greybel`: build, import, execution, REPL, web UI, and MCP commands. |
| `apps/rs/greybel-lsp-stdio` | `greybel-lsp`: language server over standard input and output. |
| `apps/rs/greybel-daemon` | `greybel-daemon`: starts and relays native programs for clients. |
| `apps/rs/greybel-runtime-stdio` | `greybel-runtime`: runtime and debugger. |
| `apps/rs/greybel-builder-stdio` | `greybel-builder`: builder and importer. |
| `apps/rs/greybel-doctor-stdio` | `greybel-doctor`: health checks, fixes, and editor game setup. |
| `apps/rs/greyhack-world-server` | `greyhack-world-server`: shared worlds and saved-world administration. |
| `apps/rs/greyhack-game-watch-stdio` | `greyhack-game-watch`: reports one message-hook port's game session to clients. |
| `apps/ts/greybel-vs` | Desktop and web VS Code extension. |
| `apps/ts/greybel-editor-web` | Browser editor. |
| `apps/ts/greybel-api-reference-site` | API reference and scripting guide. |
| `apps/rs/greyhack-setup-wizard` | `greyhack-setup`: windowed and command-line game setup. |
| `apps/rs/greybel-editor-service` | Stores projects shared by the web editor and VS Code. |
| `apps/ts/greybel-home-site` | The main.greyscript.org home page. |

Each application has its own version and release. Rust application binaries use `apps/rs/Cargo.lock`.

## Language libraries

The main Rust libraries live in `greybel/rs`.

| Component | Projects | Responsibility |
|---|---|---|
| Language frontend | `greybel-core`, `greybel-core-macros`, `greybel-symbols` | Lexing, parsing, AST storage, dialect rules, and symbols. |
| Documents and projects | `greybel-documents`, `greybel-project` | Document state, imports, `greybel.json`, profiles, builds, and runs. |
| Document providers | `greybel-documents-fs-provider`, `greybel-documents-memory-provider`, `greybel-documents-host-provider` | Files on disk, in memory, or in an editor. |
| Transpilation | `greybel-transpiler`, `greybel-bundler` | Output modes, dependency bundling, and installer generation. |
| Execution | `greybel-interpreter`, `greybel-interpreter-macros`, `greybel-runtime` | Bytecode, VM execution, native functions, debugging, and runtime services. |
| Intrinsics and metadata | `greybel-ms-intrinsics`, `greyscript-intrinsics`, `miniscript-meta`, `greyscript-meta`, `meta-utils` | Language APIs, Grey Hack emulation, and API metadata. |
| Static analysis | `greybel-type-analyzer` | Types, diagnostics, completion, navigation, and references. |
| Language services | `greybel-lsp`, `greybel-mcp` | LSP requests and MCP tools. |
| Build and deployment | `greybel-builder`, `greybel-deploy` | Editor builds and imports; the GreyScript deploy script and its command sessions. |
| Daemon and toolchain | `greybel-daemon-server`, `greybel-daemon-client`, `greybel-daemon-web`, `greybel-toolchain` | Native and browser daemons, client connections, and toolchain versions. |
| Health check | `greybel-doctor` | Checks, fixes, reports, and the doctor protocol. |
| Program clients | `greybel-runtime-client`, `greybel-builder-client` | Editor clients for runtime and builder protocols. |
| Browser services | `greybel-lsp-web`, `greybel-runtime-web`, `greybel-builder-web` | WebAssembly workers and TypeScript clients. |
| Input and output | `greybel-io`, `greybel-io-terminal`, `greybel-io-web` | Program I/O, terminals, and browser I/O. |
| API reference | `greybel-api-reference`, `greybel-api-reference-web` | Searchable API content and examples. |
| Source maps | `greybel-source-map` | Maps generated lines to source locations. |

TypeScript packages live in [`greybel/ts`](../greybel/ts/README.md).

## Grey Hack components

The world crates form layers: behavior and infrastructure, core, domains, composition, and server.

| Component | Responsibility |
|---|---|
| `greyhack-behaviour` | Game rules, formulas, limits, validation, and deterministic algorithms. |
| `greyhack-world-storage` | Database connections, transactions, schemas, migrations, and SQL. |
| `greyhack-world-programs`, `greyhack-world-effects`, `greyhack-world-modules`, `greyhack-world-router` | Program state, scheduled work, module capabilities, and protocol dispatch. |
| `greyhack-world-core` | Shared state, computers, file systems, and networks. |
| `greyhack-world-{economy,npcs,guilds,traces,services,intrusion,smart-devices,libraries,shell,missions,creation,player}` | The twelve game domains. |
| `greyhack-world` | Module assembly and world creation and loading. |
| `greyhack-world-operations`, `greyhack-world-operations-web` | World server lifecycle and its WebAssembly adapter. |
| `greyhack-terminal-text`, `greyhack-terminal-web` | Terminal text and browser rendering. |
| `greyhack-script-window`, `greyhack-script-window-web` | Script-window behavior, rendering, and WebAssembly binding. |
| `greyhack-message-hook-client`, `greyhack-game-watch` | Message-hook client and game-watch server. |
| `greyhack-setup` | Game discovery and BepInEx, hook, and port setup. |
| `greybel/dotnet/greyhack-message-hook` | BepInEx plugin connecting external tools to Grey Hack. |
| `greybel/dotnet/greyhack-test-support` | Headless game and test-plugin infrastructure. |
| `greybel/dotnet/greyhack-util` | Contract, asset, and protocol extraction and generation. |
| `greybel/dotnet/greyhack-browser` | In-game browser plugin and its native renderer. |

See [Grey Hack integration](greyhack-integration.md) and [Headless game testing](game-testing.md).

## Protocols and schemas

[typeport](https://github.com/ayecue/typeport) defines the protocol and schema languages, version histories, duplex runtimes, codecs, and code generator. Its [protocol definitions](https://github.com/ayecue/typeport/blob/main/docs/protocols.md) and [duplex specification](https://github.com/ayecue/typeport/blob/main/libs/duplex/SPEC.md) describe the language and runtime behavior. The message hook compiles the `Typeport.*.Sources` NuGet packages into one assembly because Unity loads one assembly per plugin.

## Rendering and assets

- `text-mesh/rs` implements TextMesh Pro-compatible rich text, layout, output formats, font data, and WebGL rendering.
- `text-mesh/shaders` contains GLSL shader ports; `text-mesh/unity` records Unity reference fixtures.
- `assets/rs/asset-bundle` reads and writes compressed asset bundles and fingerprints.
- `assets/rs/greyhack-*-assets` embeds game terminal and world data; `assets/dotnet` provides C# bundle support.

## Mono compatibility

`mono/rs` reproduces Grey Hack's Mono behavior for numbers, strings, seeded random numbers, dictionary ordering, and regular expressions. `mono/dotnet` records reference fixtures and provides the native Mono regex implementation.

## Shared utilities

- `common/rs/thin-str` provides compact shared immutable strings.
- `common/rs/vscode-uri` implements VS Code-compatible URI and path handling.
- [`common/ts`](../common/ts/README.md) contains shared TypeScript helpers.

## Protocol and generated-code boundaries

Protocols are declared in `protocols/<name>/model.protocol` and schemas in `schemas/<name>/model.schema`, with versions in their `.history` folders. Protocols import shared schema types.

The definitions are the source of truth. `typeport generate` writes the checked-in Rust, TypeScript, C#, and GreyScript targets listed in `typeport.toml`; owning tests write the few outputs it cannot describe. Do not edit generated output directly.
