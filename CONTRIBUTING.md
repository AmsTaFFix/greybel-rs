# Contributing

Bug reports and pull requests are welcome. This guide covers what a pull request needs; [Development](docs/development.md) and [Testing](docs/testing.md) have the details.

## Setup

Install the prerequisites listed in [Development](docs/development.md#prerequisites), then run from the repository root:

```sh
make install-tools  # reman, typeport and reman's workers, pinned by tools.toml and reman.lock
make install        # TypeScript packages and .NET tools
```

## Checks

```sh
make lint                       # every lint task
make test                       # unit and integration tests
reman test --since origin/main  # only the tests of packages changed since origin/main, and their dependents
```

`make format` applies the formatters. `make lint` also runs `op-lint` and `padding`, which need a private maintainer tool; they fail without it, and CI doesn't run them. After changing a schema, protocol or generator, run `make generate` and commit the generated files.

## Change files

A pull request that changes a package needs a change file naming it:

```sh
reman change rs/greybel-core:patch -m "Hover shows the documentation of imported functions."
reman change rs/greybel-core:none ts/greybel-vs:none -m "Rename internal helpers."
```

Each command writes a file to `.changes/pending/`; commit it with your changes. Package names look like `rs/greybel-core`, `ts/greybel-vs` or `dotnet/GreyHackMessageHook`. CI's error message names the packages that need one, `reman graph --all` lists every package, and `reman show <package>` shows a package's folder.

| Level | Use for |
|---|---|
| `patch` | Bug fixes |
| `minor` | New features that keep existing behaviour working |
| `major` | Changes that break existing scripts, settings or APIs |
| `none` | Changes that need no release, such as refactoring or internal tooling |

The message goes into the changelog: one short sentence describing the new behaviour. Pull requests that only change documentation, READMEs, tests, benchmarks or examples need no change file.

CI's `changes` job runs `reman check --base <pull request base>` and fails when a changed package has no change file. Run `reman check --base origin/main` to check locally.

## Versions and changelogs

Don't edit versions, `CHANGELOG.md` files or `.changes/release.toml`. The maintainer produces them from the change files at release time ([Releases](docs/development.md#releases)).

## Pull requests

CI runs of first-time contributors wait for a maintainer's approval. [CI and releases](docs/ci.md) describes the jobs.
