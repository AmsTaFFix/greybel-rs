# greybel-doctor

The checks of `greybel doctor` and their fixes: Greybel's companion programs and the download mark that lets the
system block them, a newer release, the toolchain store, the daemon and its version, Grey Hack's BepInEx, message
hook, duplicate `libsteam_api.dylib`, features and Steam launch option, and whether the message hook responds. The
CLI, the setup wizard and the MCP server use it. Its `greybel-doctor` program (`apps/rs/greybel-doctor-stdio`), a task
of the daemon, serves the [`doctor` protocol](../../../protocols/doctor/model.protocol) for VS Code: the checks, their
fixes and the setup page's changes to Grey Hack, so editors need no `greybel` CLI.

| Item | Contents |
|---|---|
| `Doctor` | `check` (every check), `check_greybel` (programs, toolchain, daemon), `check_game`, and `apply` of one `Fix` |
| `DoctorOptions` | This Greybel's version and program folder, whether it updates itself, the toolchain folder, the release feed, the daemon port, the game folder and the hook port |
| `DoctorServer`, `DoctorProgram` | The doctor protocol's provider, and the `greybel-doctor` program (feature `program`) that serves it on standard input and output; it reports no `update-greybel` and refuses `update-daemon`, which the editor applies through the daemon-host protocol |
| `DoctorReport`, `Check`, `Fix` | The report, generated from [`schemas/doctor`](../../../schemas/doctor/model.schema) |
| `DaemonHost`, `SetupSource` | The daemon and the downloads of BepInEx and the message hook, which tests replace |
| `SelfUpdate`, `CompanionCheck`, `ReleaseLookup` | The replacement of greybel and its companion programs with a release |

The checks only read: they never start a daemon, change a file or remove a download mark; a blocked program's check
names the command that removes the mark (`ProgramBlock::unblock_command`).

```sh
cargo nextest run -p greybel-doctor
```

The tests check and fix fake program folders, toolchain stores, game layouts, a fake daemon host and a mock message
hook; the CLI's tests cover the update of greybel itself, and greybel-doctor-stdio's tests the protocol through a real
daemon that starts the `greybel-doctor` program. `typeport generate` regenerates greybel-vs's report types and protocol
modules.
