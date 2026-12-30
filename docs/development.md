# Development

New contributors start with [CONTRIBUTING.md](../CONTRIBUTING.md).

## Prerequisites

Install the tools required by the workspaces you modify:

- Rust and Cargo, plus nightly `rustfmt` for the repository's formatting rules.
- [cargo-nextest](https://nexte.st) and [cargo-insta](https://insta.rs).
- Node.js and pnpm for TypeScript packages.
- The .NET SDK for C# projects and proxy tests.
- `wasm-bindgen-cli` for WebAssembly tests.

```sh
rustup toolchain install nightly --component rustfmt
rustup target add wasm32-unknown-unknown
cargo install --locked cargo-nextest cargo-insta
cargo install --locked wasm-bindgen-cli --version 0.2.130
make install-tools
make install
```

`make install-tools` installs the reman and [typeport](https://github.com/ayecue/typeport) versions in `tools.toml` and the workers pinned by `reman.lock`. It also configures `diff.typeport-history.textconv` so `git diff` renders history data files as text. `make install` installs TypeScript dependencies and restores .NET tools.

## Development programs

Development programs belong to `dev/<branch>`, based on the checkout's branch at build time. A detached HEAD uses the short commit; missing git metadata produces `dev/unknown`, and unsupported characters become `-`. Only release builds set `GREYBEL_RELEASE_BUILD`, which uses greybel-cli's version instead. `greybel --version` prints the resulting name, such as `greybel dev/main`.

```sh
make install-toolchain
```

This runs the `toolchain` task in `apps/rs/reman.toml`, builds the programs (`TOOLCHAIN_PROFILE=debug` selects debug builds), and installs them in `toolchains/dev/<branch>` of the toolchain store. The store is `greybel/toolchains` in the user's data folder unless `GREYBEL_TOOLCHAINS` overrides it. Installation stops daemons using that development toolchain before replacing its files.

Development editors and CLI builds request their exact `dev/<branch>`; they do not download or update it. A missing toolchain produces a command to install it. A checkout-built `greybel` can also install its development programs from binaries beside it on first use. Unused development toolchains expire after 30 days, like release versions.

## Repository checks

Run commands from the repository root. The `Makefile` invokes [reman](https://github.com/ayecue/reman), which selects relevant workspaces and packages.

| Command | Purpose |
|---|---|
| `make generate` | Rewrite generated Rust, TypeScript, C#, TextMate, and GreyScript files, then rebuild their consumers. Required after changing a schema, protocol, or generator. |
| `make check` | Check generated files and change-file coverage. |
| `make lint` | Run all lint checks, including schema and protocol histories. |
| `make format` | Apply Rust, TypeScript, and C# formatters. |
| `make test-unit` | Run Rust source and doc tests, TypeScript tests, and .NET tests. |
| `make test-integration` | Run Rust integration, WebAssembly, proxy, and VS Code extension tests. |
| `make test` | Run unit and integration suites. |
| `make test-game` | Run tests in copies of Grey Hack under `target/`, cloned from `GREY_HACK_PATH` without modifying the installation. |

Use `make help` for language-specific targets. `REMAN_FLAGS` passes options to reman:

```sh
make test REMAN_FLAGS=--since
make lint REMAN_FLAGS=--dry-run
```

`--since` selects packages changed since the last release and their dependents.

## Individual workspaces

From a Rust workspace such as `greybel/rs`:

```sh
cargo nextest run --workspace
cargo test --workspace --doc
cargo clippy --workspace --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

The other Rust workspaces are `apps/rs`, `text-mesh/rs`, `assets/rs`, `mono/rs`, and `common/rs`.

Install TypeScript shared dependencies before applications:

```sh
cd common/ts && pnpm install
cd ../../greybel/ts && pnpm install && pnpm test
cd ../../apps/ts && pnpm install && pnpm test
```

See workspace READMEs for package-specific commands.

## Formatting

- Rust uses nightly rustfmt.
- TypeScript uses ESLint fixes and Prettier, including repository lint rules.
- C# uses CSharpier and `.csharpierignore`.
- Generated `*.generated.ts` and `*.g.cs` files use generator formatting.

Use `make format-rust`, `make format-ts`, or `make format-cs` for one language, or the corresponding lint target to check without editing.

## Build output

All Cargo workspaces share `target/` through `.cargo/config.toml`; TypeScript WebAssembly builds write to `target/wasm/`. Binary and example names must be unique across Cargo workspaces because they share output directories.

## Change files

Every release-relevant change to a reman project requires a change file. Tests, benchmarks, examples, and README files are excluded from release accounting:

```sh
reman change rs/greybel-core:minor -m "Describe the change"
reman change rs/greybel-core:none -m "Update internal tests"
```

The first paragraph of the note is its title, with at most 100 characters; put details after a blank line. Use `major`, `minor`, or `patch` for released changes and `none` when no release is required. `reman check` reports released projects whose changes lack a pending change file; CI's `changes` job runs it against a pull request's base. See the [reman reference](https://github.com/ayecue/reman) for syntax and project identifiers.

## Releases

Versions and changelogs change only at release time, never in pull requests. Preview the release with `reman plan`, then run **Actions → Release → Run workflow** on `main`. After `github-release` approval, the [release workflow](ci.md#releases-releaseyml) runs `reman release prepare` (versions, changelogs, `.changes/release.toml`), pushes the `release` commit to `main`, and publishes it. Publishing the drafts and marketplace publication need one more approval each.

The fallback is a local preparation; pushing a commit that changes `.changes/release.toml` to `main` starts the same workflow:

```sh
reman check
reman release prepare
git add -A
git commit -m "release"
git push
```

Use `--dry-run` before preparation or publishing to inspect operations.

## Paths and generated files

Do not use relative `../` chains across workspace boundaries for repository resources:

- Rust uses environment values from `.cargo/config.toml`, such as `PROTOCOLS` and `SCHEMAS`.
- .NET uses `Directory.Build.props`, including `GreybelRust`.
- TypeScript tests use `inject(name)` with configured paths.

`typeport generate` writes root `typeport.toml` targets from protocols and schemas; owning tests write the few other generated files. Change the source definition or generator rather than generated output.
