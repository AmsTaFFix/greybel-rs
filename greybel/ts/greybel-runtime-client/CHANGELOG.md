# greybel-runtime-client

## 0.2.1 · 2026-12-31

### Patch changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

### Dependencies

- Update `ts/greybel-daemon-client` 0.2.0 to 0.2.1, `ts/greyhack-world-operations` 0.1.1 to 0.1.2.

## 0.2.0 · 2026-12-18

### Minor changes

- - **Daemon:** `greybel-daemon` (one per machine, 127.0.0.1:41741, token file in the data folder) runs `greybel-runtime`, `greybel-builder` and one `greyhack-world-server` per seed as tasks, relays their protocol channels to the client, and stops after an idle time. New protocols: `daemon`, `task` and `daemon-host`, which never gets another major version, so clients of any version reach daemons of any version.
  - **Crates:** `greybel-daemon-server`, `greybel-daemon-client`, `greybel-runtime-client`, `greybel-builder-client`, `greybel-toolchain` and `greybel-data-manager`. `greybel-daemon-web` runs the same daemon in a web worker (VS Code for the Web, the WebAssembly fallback, the web editor).
  - **CLI:** commands request their programs from the daemon. New: `greybel daemon stop|update`, `greybel daemon tasks`, `greybel daemon kill <task>`, `greybel daemon toolchain list|install|remove|path`, `greybel world list|delete` (`delete --stop` stops a running world first), `--daemon-port`, `--daemon-idle-timeout`, `--daemon-auto-update`, `--own-world`.
  - **Toolchains:** versions are stored side by side in `greybel/toolchains` of the data folder (`GREYBEL_TOOLCHAINS` names another folder); the daemon installs, locks and prunes them.
  - **One copy of the programs:** `greybel` and its MCP server install their version into the toolchain store before they first need a program, copying the programs of the release archive beside `greybel` when they are that version and carry no download mark, otherwise downloading the release; VS Code uses the same folder. The daemon and every task, of `greybel`, MCP or VS Code, run from the store, and a task without a version runs the daemon's own.
  - Every program of the release prints its version with `--version`.
  - `greybel-daemon toolchain install` installs its own version in the toolchain store and exits; installs of one version, by any program, run one at a time, so concurrent ones download it once. `--from <folder>` installs the programs of a build instead, replacing an installed one after stopping the daemons of that version. `greybel-daemon stop --port <port>` stops the daemon of a port and succeeds when none runs.
  - `greybel-daemon toolchain install --from` stops only the daemons of the version that run from the same toolchain store; the daemon-host protocol's `DaemonDescription.toolchain_folder` names a daemon's store.
  - Programs built outside the release workflow belong to the toolchain `dev/<branch>` of their checkout, which `--version` prints: `greybel` and VS Code built from a checkout use `greybel/toolchains/dev/<branch>`, which `make install-toolchain` installs and nothing downloads or updates, so local builds never replace a release.
  - A version folder of the toolchain store counts as installed only with every program.
  - **Versions:** a refused client learns both versions and which side to update (`ConnectionFailure::version_refusal()`).
  - **Saved worlds:** `greyhack-world-server store` runs as a daemon task and serves the world-store protocol (`protocols/world-store`): `ListWorlds` lists file size, timestamps and format readability, and `DeleteWorld` deletes through the seed and index locks, refusing a busy world and failing for an unknown seed. `schemas/world-list` defines the list entries for Rust and TypeScript.
  - **Protocol crates:** runtime, builder, io-web, documents-host-provider and world-host expose the features `protocol`, `program` (default) and `game`. Documents 1.1 accepts messages up to 16 MiB; io 2.0 adds `OutputLimit`, `ProgramStart`, `OutputBatch.update`, which ends a terminal update with its print count, work and Grey Hack's game frame, `Output.Print.original`, the text the program printed when the terminal extension regrouped a transaction's commands, and `PollKey.has_key_capture`, which tells the page whether the program reads the presses and active keys or only the key.
  - **Upgrade:** `--world-port` is `--daemon-port`; `greybel world serve` is removed; `greybel world reset --world-port` is `greybel world reset --seed`; `greybel-runtime-world` is removed (test worlds are in `greybel-test-support`).
  - When something other than a Greybel daemon of the user uses the daemon port, CLI, MCP and VS Code say the port is used by another program and name `--daemon-port`, `GREYBEL_DAEMON_PORT` and `greybel.daemon.port`; the daemon writes its token file before it listens.
  - The daemon removes its token file when it stops, unless a daemon that replaced it on the same port wrote its own token there.
  - Concurrent clients use the OS file lock `<port>.start.lock` in the daemon folder to serialize daemon starts, and wait at most 40 s for the lock.
  - A daemon owns the OS file lock `<port>.run.lock`, which records its process id, port, toolchain and start time, from before it binds the port until it exits; the system releases the lock when the daemon is killed, so the next start needs no cleanup.
  - CLI, MCP and VS Code do not start a duplicate daemon when the run lock has an owner: they report its process id when it doesn't accept connections on the port within 30 s, or when it doesn't respond within 10 s.
  - `greybel-daemon start --port <port>` starts the daemon in the background unless one runs, prints its process id and exits; VS Code starts the daemon with it.
  - After an update by greybel 0.2.0, which replaces only `greybel`, the new `greybel` downloads its version's programs; when its programs can't be installed, a command says why.
  - Saved worlds of greybel 0.2.0 open after the update; the world layout's fingerprint ignores SQL comments and formatting.
  - A daemon that doesn't respond within 30 s of its start is stopped, and CLI, MCP and VS Code say so.
  - A run retains its world server until it ends, so the world server's idle timeout can't end it while the run starts. A world server in shutdown is not reported as running or assigned to a run; a request for the same seed waits for the previous server to exit, then starts a new one. The task protocol's `Retain` and `Release` retain the service while a run uses it.
  - A world reset retains its world server until it connects to it, so the world server's idle timeout can't end it in between.
  - `--worlds` and `GREYBEL_WORLDS` resolve relative paths against the folder `greybel` runs in, not the daemon's folder, so the world server saves the worlds there and `doctor` checks that folder.
  - A run, debug session, build or import whose program ends while it starts fails at once with the program's exit code and the last lines of its log, in VS Code, `greybel` and MCP.
  - The world server closes a run's connection and releases its memory when the run ends, so its memory stays flat across any number of runs.

### Patch changes

- ts/greybel-daemon-client: - When macOS or Windows refuses to run one of Greybel's programs, `greybel`, the daemon's tasks and VS Code name the program, the cause and the fix instead of a bare start error or `SIGKILL`: Gatekeeper's download mark (System Settings › Privacy & Security or `xattr -dr com.apple.quarantine <folder>`), Microsoft Defender (Protection history and the false-positive submission portal), Smart App Control or App Control, and AppLocker policies, with `Unblock-File` advice for files that carry Windows' download mark. The original error follows in parentheses (`ProgramBlock` in Rust and TypeScript).
  - On Windows, a missing program is reported with the hint that antivirus software may have removed it.
  - VS Code and the TypeScript daemon client report a daemon program that can't start with its start error.
  - `docs/cli.md` explains what to do when macOS or Windows blocks the programs, which aren't signed yet.
- ts/greyhack-world-operations: # Grey Hack 0.9.7449

  Greybel follows Grey Hack 0.9.7449:

  - **Script windows:** the game's new `create_window` and its widgets work in the simulator, VS Code, the web editor, Greybel MCP and in-game runs; see "Script windows".
  - **Reserved class names:** `window`, `container` and `widget` are now API types, so a class named `window`, `container` or `widget` is reported as the name of an API type; rename it, as Grey Hack's `typeof` returns these names for its window objects. Variables with these names still work.
  - **Library names:** the simulated world checks library names as the game does: a library in `/lib` must be named after the library it stands for, so a link to another library or a renamed copy of one no longer counts for services, `kernel_version`, `net_use`, port versions or the startup check, and "Unexpected library found" names the service's library. `net_use(ip, 0)` follows a link from `/lib/kernel_router.so` to a valid kernel elsewhere, as the game does, instead of returning null.
  - **Library updates:** a computer applies each reported library update once, following the game's update revisions; replacing a library file after its report does not change its version when another library is reported.
  - **Guilds:** selling shares so a guild's bank account no longer controls a company turns the guild's Admin Restore for that company back on; the company leaves the guild only with the last share.
  - **Network restores:** a network administrator's restore also restores the smartphones of the network's NPCs.
  - **System files:** generated routers and computers end each line of `/etc/passwd` with a line break, as in the game; account changes and the player's computer still trim the last one. The simulated world follows the game's permissions for recreated system logs, `/var/system.log` and `/etc/passwd`.
  - **NPC lateness:** a phone alarm that makes an NPC late makes them late from their commute that day until the alarm rings, at most three hours after the commute, and setting the alarm again while they're late does not end that lateness. Saved worlds store pending lateness.
  - **NPC hiring:** a hired NPC takes the place of the dead or fired NPC of the same job on that computer: the new account takes the old account's place in the account list, and the old NPC is removed from the staff along with their account, home folder, mail account and smartphone. The computer is then generated again as the game does: changes made to it are lost, and the hire's account and home folder take the replaced NPC's place with that account's generated password. A network administrator's restore retains hired NPCs instead of removing them. A hire works the night shift only when a colleague still available for work has the day shift; dead or fired colleagues no longer count.
  - **Service daemons:** `shell.launch` on a service daemon the game runs itself (`smtpd`, `criminald`, `employeesd`, `studentsd`, `accountsd`, `camd`, `sappl` or `adbd`) prints that the service cannot be started or stopped manually and returns false, as in the game. In the simulated world these daemons are binaries named after their command, and launching any other binary that is neither a script nor a desktop program prints the game's "only script-based commands" error.
  - **Smartphones of hired NPCs:** once a subnet's last address is in use, a hired NPC's smartphone takes the subnet's first free address.
  - **Smartphone ADB:** `install_smartphone_adb` installs the network's version of `libadb.so` in `/lib` and gives port 5555 that version, as the game does when an NPC sets up ADB on their smartphone.
  - **World data:** the simulated world uses Grey Hack 0.9.7449's mission data and texts, including the evidence of the procedural sabotage missions, the reworded mission files and the usage texts of `repod` and `rshelld`, which `command_info` now returns.
  - **Contracts:** the message hook's game contracts are updated to Grey Hack 0.9.7449, with its script window messages (greyhack 2.0 `GuiOpsClientRpc` and `GuiEventServerRpc`).
- ts/greybel-daemon-client: JSON formats shared between programs use typedef schemas with generated Rust, TypeScript and C# types: `greybel game --json` (`schemas/greyhack-setup`), the editor service (`schemas/editor-service`), the release feed (`schemas/greybel-release`), message-hook payloads and source maps (`schemas/message-hook`, `schemas/source-map`, `schemas/greybel-build`), `worlds.json` (`schemas/world-index`), `greybel world list --json` (`schemas/world-list`), `toolchains.json` (`schemas/toolchain-index`), `update-check.json` (`schemas/update-check`) and greybel-vs's settings (`schemas/greybel-vs`).

  - Builds write `.greybel-source-maps.json` into the output folder (CLI, MCP, VS Code); the MCP `source_position` tool maps a built line back to its source.
  - Default ports and idle timeouts are protocol constants: `DEFAULT_PORT` of greyhack 2.0 (7777) and of daemon (41741), `DEFAULT_IDLE_TIMEOUT_SECONDS` of daemon and world 1.1. greyhack-message-hook-client's `Client` is in the default feature `client`.
  - The editor service responds to an invalid body with `400` and the path, line and column of the first wrong value (was `422`); its Docker image builds from the repository root.
  - **Upgrade (`greybel game --json`):** each line is an object named after its event (`{"progress":{"message":"text"}}`) instead of a `type` field; `readiness` is an object named after its state (`{"Ready":{"port":7777}}`) instead of `kind`; BepInEx majors are `"Stable"` and `"Beta"`.
  - **Upgrade (Rust):** greyhack-message-hook-client's `ContextBreakpoint` is `Breakpoint`, variables are a `BTreeMap<String, String>`, and payloads use typecast-json instead of serde. greybel-source-map's `serde` feature is removed (use `LineMap`, feature `json`).
- ts/greyhack-world-operations: - Each editor starts programs from its own release range. An `io` compatibility change starts a new range, so editors never start programs with an incompatible `io` major.
