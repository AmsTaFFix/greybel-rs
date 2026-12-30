# Testing

## Test suites

Run standard suites from the repository root:

```sh
make test-unit
make test-integration
make test
```

Use `make test-game` for tests requiring an installed Grey Hack game; see [Headless game testing](game-testing.md). To test projects changed since the last release and their dependents:

```sh
make test REMAN_FLAGS=--since
```

## Test organization

- Name tests for expected behavior, such as `should_widen_a_list_on_push` or `ShouldWidenAListOnPush`.
- Cover one behavior per test in Arrange, Act, Assert order.
- Put shared setup and builders in test-support modules, not test case files.
- Prefer public APIs; use unit tests when private access is required.
- Put snapshot assertions in the test function so snapshot names identify its module.

### Rust integration tests

A crate's integration tests form one binary through `tests/main.rs`:

```text
tests/
├── main.rs
├── parse.rs
├── support/
│   ├── mod.rs
│   └── parse.rs
├── fixtures/
└── snapshots/
```

`main.rs` declares test modules and `support`. Import helpers with `use crate::support;`. Helpers for one module belong in `tests/support/<module>.rs`; shared helpers belong in `support/mod.rs` or another support module. Only tests requiring another compilation target, such as WebAssembly, use a separate test binary.

From the crate's Rust workspace, run one integration-test module with:

```sh
cargo nextest run -p <crate> <module>::
```

### Rust unit tests

Unit tests mirror source layout in a neighboring `tests/` directory:

```text
src/ast/atoms.rs
src/ast/tests/atoms.rs
src/ast/tests/support/atoms.rs
```

The source module uses `#[cfg(test)]` and `#[path = "tests/atoms.rs"]` to include its tests, giving them private access without putting cases in source files. Helpers used by several modules belong in a shared test-support module declared by their parent. Methods needed only by tests belong in test support.

### TypeScript and .NET

TypeScript tests use `test/support/` and names such as `it('should widen a list on push')`. C# tests use `tests/Support/` and names such as `ShouldWidenAListOnPush`.

### Cross-project helpers

Use a workspace test-support crate only for helpers or fixtures shared by multiple projects:

- `greybel-test-support`: `ExampleFolder::instance()` builds shared example programs once per build; `SnapshotFolder` creates content-named folders for other shared files.
- `duplex-test-support`, published by typeport: in-memory drivers, manual scheduling, and conformance fixtures.
- `text-mesh-test-support`: text-mesh fixtures and helpers.

Helpers used by one crate belong in that crate's test support directory.

## Snapshots

Insta snapshots live in `tests/snapshots/`. From the relevant Rust workspace:

```sh
cargo insta test --workspace --review
```

Accept all snapshot changes from a nextest run with:

```sh
INSTA_UPDATE=always cargo nextest run
```

Compatibility fixtures from TypeScript implementations are inputs to Rust tests. Review behavior changes before updating fixtures or snapshots to match new output.

## WebAssembly tests

From `greybel/rs`:

```sh
cargo test -p greyscript-intrinsics --target wasm32-unknown-unknown --test web
cargo test -p greyhack-world --target wasm32-unknown-unknown --test web
cargo test -p greybel-runtime-web --target wasm32-unknown-unknown --test web
```

The runner must match the `wasm-bindgen` version in `Cargo.lock`; development setup installs `wasm-bindgen-cli` 0.2.130.

## Proxy and VS Code tests

Run message-hook client tests against the .NET proxy from `greybel/rs`:

```sh
cargo nextest run -p greyhack-message-hook-client --features dotnet
```

The .NET SDK is required. See [Proxy bridge without Grey Hack](game-testing.md#proxy-bridge-without-grey-hack) for proxy behavior.

After installing Playwright Chromium with `reman run install --task browsers`, run extension tests from `apps/ts/greybel-vs`:

```sh
pnpm test:desktop
pnpm test:web
```

Desktop tests build programs into a temporary toolchain store and use checkout-specific daemon ports and folders, so separate checkouts can run them at the same time; a second run in the same checkout fails while the first runs. Rebuild affected WebAssembly workers after changing their protocols or services.

## Unity reference fixtures

Text-mesh tests compare output with recorded TextMesh Pro behavior. From `text-mesh/rs`, refresh fixtures with `REFRESH_REFERENCE=1` and `cargo test`, not nextest:

```sh
REFRESH_REFERENCE=1 cargo test <test-options>
```

Nextest's separate processes could refresh a fixture more than once. Unity reference projects require their recorded Unity version.

## External resources

Locate resources outside a package through workspace configuration, not relative paths crossing workspace boundaries:

- Rust: `.cargo/config.toml`, including `PROTOCOLS` and `SCHEMAS`.
- TypeScript: `inject(name)` and configured test paths.
- .NET: `Directory.Build.props` and assembly metadata.

## Benchmarks

From `greybel/rs`:

```sh
cargo bench -p greybel-core
cargo bench -p greybel-transpiler
cargo bench -p greybel-interpreter
cargo bench -p greybel-type-analyzer
```

The core, transpiler, and type-analyzer benchmarks use `greybel/benches/corpus/`.
