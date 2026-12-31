# vm

Runs repository commands in virtual machines, so Windows and Linux can be tested from the Mac without a workspace per
run. The guest runs the same `reman` tasks as the host and CI; `vm` copies the working tree into the guest, runs
one command there, prints its log as it is written and exits with the command's exit code.

```mermaid
flowchart LR
  subgraph Host
    A["cargo vm test windows"] --> B["snapshot of HEAD + uncommitted changes<br/>refs/vm/windows/snapshot"]
    B --> C["target/vm/windows/<br/>snapshot.bundle, request.json"]
    A --> L["target/vm/windows/logs/"]
  end
  subgraph "Guest (Windows)"
    D["guest/windows/run.ps1<br/>or guest/linux/run.sh"] --> E["fetch the bundle into its own clone,<br/>check out the snapshot"]
    E --> F["the build environment<br/>(MSVC, LLVM, Node, .NET, Git's sh)"]
    F --> G["reman test ..."]
  end
  C -- "shared folder \\Mac\greybel-rs" --> D
  A -- "prlctl exec" --> D
  G -- "log, status.json" --> L
```

## Setup

1. Create the machine in Parallels Desktop with Parallels Tools: Windows 11, or Ubuntu (24.04 or later) from the
   installation assistant's download.
2. Copy `tools/vm/vm.example.toml` to `vm.local.toml` at the repository root (ignored by git) and set the machine's
   `id` (`prlctl list --all`); a Linux machine also names the `user` its commands run as.
3. `cargo vm provision <machine>` installs what the repository needs in the guest, then syncs:
   - Windows: Visual Studio Build Tools, Git, LLVM, Node, pnpm, .NET, Rust, cargo-nextest and wasm-bindgen-cli.
   - Linux: Ubuntu's build tools, Xvfb and the libraries VS Code, Chromium and .NET need (with `apt`, as root), then
     Node, pnpm, .NET, Rust, cargo-nextest and wasm-bindgen-cli in the user's home.

   It runs again without reinstalling what is current; pnpm's and wasm-bindgen's versions come from the repository
   (`packageManager`, `greybel/rs/Cargo.lock`).

A machine's `[machines.<name>.environment]` table sets variables for its commands, such as `GREY_HACK_PATH`, which the
game suite (`cargo vm test windows game`) needs to find Grey Hack.

`vm` shares the repository with the machine, read-write: Windows sees it as `\\Mac\<folder name>`, Linux as
`/media/psf/<folder name>`. The guest builds in its own clone (`repository`), since builds in a shared folder are slow
and can't create links. Linux runs commands under `xvfb-run` when there's no display, as CI does. Guest builds skip
debug info, which is most of a build folder's size.

## Commands

| Command | Effect |
| --- | --- |
| `cargo vm sync <machine>` | Copies the working tree into the guest's clone. |
| `cargo vm run <machine> [--directory DIR] -- <command>` | Syncs, then runs `<command>` in the clone or its folder `DIR`. |
| `cargo vm test <machine> [suites and options]` | Syncs, then runs `reman test ...`, for example `install build unit integration --no-fail-fast`. |
| `cargo vm clean <machine>` | Ends the test processes a run left behind: the repository's programs, the game, `dotnet`, Node, VS Code and browsers. |
| `cargo vm scan windows <paths>` | Scans executables with Windows Defender (exit code 2 when it finds threats); Windows only. |
| `cargo vm provision <machine>` | Installs or updates the toolchains, then syncs. |

Every command writes its log to `target/vm/<machine>/logs/`.

## Syncing

A snapshot is a commit of the working tree on top of `HEAD`, built in a separate index: the repository's index, and
what is staged in it, stay as they are. `refs/vm/<machine>/snapshot` names the latest snapshot and
`refs/vm/<machine>/guest` the one the guest has, so a bundle carries only what changed since. When the guest lacks
that snapshot, for example after the machine was reset, `vm` sends the full history once.

## Windows Defender

Defender's machine-learning detections flag some Rust test executables, differently per build
(`TrojanDropper:Win32/Dapato!pz` on one of text-mesh-layout's). Provisioning therefore excludes the guest's
`target` folder from real-time scans, and nothing else. The log of each run names what Defender quarantined
during it. `cargo vm scan` checks executables outside the exclusion, for example
`cargo vm scan windows target/release/greybel.exe` after a release build.

## Troubleshooting

- `PrlJob_<id>: Invalid argument`: Parallels failed to start the script or to report its end; `vm` tries again up to
  three times when the script wrote no status.
- A run fails with files in use: `cargo vm clean <machine>` ends what an earlier run left behind.
