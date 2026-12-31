# Protocols

Each folder is a duplex protocol: a hand-written `model.protocol` and the `.history` that records its versions.
[typeport](https://github.com/ayecue/typeport) defines the language, the versioning rules, the runtimes and the
generators: see its [protocol definitions](https://github.com/ayecue/typeport/blob/main/docs/protocols.md),
[code generation](https://github.com/ayecue/typeport/blob/main/docs/generation.md) and the
[duplex specification](https://github.com/ayecue/typeport/blob/main/libs/duplex/SPEC.md).

The data types that both roles of a protocol use, or that several crates or packages pass on, belong in a schema of
[`schemas/`](../schemas/README.md), which the protocol imports (`use io 1.0;`). The modules of each role then refer to
the schema's module, so a crate or package that serves both roles has one type for each of them.

[`greyhack/`](greyhack/) is written by `greybel/dotnet/greyhack-util` from Grey Hack's network contracts.

## Versions

Edit the model, then, from the repository root:

```sh
typeport status protocols/io --root schemas      # the version the model describes
typeport commit protocols/io --root schemas      # records it: rewrites the open version, or creates one after a confirmation
typeport check schemas/*/ protocols/*/           # fails when a model has changes its history doesn't record
typeport diff protocols/io 1.0 2.0 --root schemas
typeport generate                                # rewrites the files of typeport.toml's targets
```

`commit` compares the model with the newest locked version: only additions make a new minor, anything else a new
major. Until it is locked, the newest version is open and each `commit` rewrites it. `reman release prepare` locks the
open version of each definition it releases and of the schemas it imports, with the `lock` command of
`[languages.duplex]` in the root `reman.toml`. `git diff` prints `.history` data files as text once
`git config diff.typeport-history.textconv "typeport show"` is set, as `make install-tools` does.

A major that marks the older majors `unsupported` without a migration ships only in a release outside the caret range
of the previous release, which editors request as their toolchain (`^<version>`, greybel-vs's
`ToolchainVersion.createRequest`): a minor release in 0.x, a major release from 1.0 on. Released editors then never
start a program of the new major, and new editors never start one of an older major.

## Generated code

The root `typeport.toml` lists every checked-in generated file: the Rust modules in each crate's `bindings` folder,
the TypeScript modules of the packages, the C# files of the message hook, its proxy and the test support, and the
GreyScript codecs. Tests generate the few files it can't describe, with `UPDATE_TS=1`, `UPDATE_CS=1` or
`UPDATE_GREYSCRIPT=1`; `reman generate` runs typeport and those tests.
