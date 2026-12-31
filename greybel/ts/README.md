# Greybel TypeScript workspace

TypeScript workers, page hosts, protocol bindings and TextMate resources for
GreyScript and MiniScript. The applications live in [`apps/ts`](../../apps/ts/).

The workspace uses packages from [`common/ts`](../../common/ts/) through the `overrides` in
`pnpm-workspace.yaml`, and typeport's `@typeport/*` packages from npm. Run `pnpm install` in `common/ts` first, then here.

From `greybel/ts`:

```sh
pnpm install
pnpm test
pnpm typecheck
pnpm build          # builds every package's dist/
pnpm format
pnpm format:check
```

## WebAssembly packages

A module imports a Rust crate from the Greybel Cargo workspace as
`crates/<crate>`. `wasm-host` runs Cargo, the wasm-bindgen CLI version locked by
`Cargo.lock`, and Binaryen's `wasm-opt`. The emitted `<crate>.wasm` is placed
next to the JavaScript bundle, never inlined. Packages with an export map expose it as
`<package>/<crate>.wasm`; other packages ship it at `<package>/dist/<crate>.wasm`.

`createWasmWorkerConfig` creates the Vite configuration of a worker that
instantiates the crate and then enters its
`#[wasm_bindgen(start, private)]` function. The host supplies the WebAssembly
to `serveWasm` from `wasm-host/worker` as a URL, bytes, or module. Messages are
queued until instantiation completes. Tests locate external folders through
`inject(name)` and the paths in `config.ts`.

## Generated TypeScript and grammars

`typeport generate` writes the protocol and schema modules of the root `typeport.toml`. Rust crate tests check the
API-name rules in the TextMate grammars and the few modules typeport can't describe. From `greybel/rs`:

```sh
cargo test -p <crate>                 # check generated files
UPDATE_TS=1 cargo test -p <crate>     # rewrite generated files
```

From the repository root, `reman generate --since HEAD` rewrites the generated files of every changed crate and its
dependents, rebuilds the packages that read them and installs the checkout's development toolchain.

For the grammars, use `greyscript-meta` or `miniscript-meta`; see
[`greyscript-textmate`](greyscript-textmate/README.md) and
[`miniscript-textmate`](miniscript-textmate/README.md).
