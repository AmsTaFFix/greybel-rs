---
rs/greybel-daemon-server: minor
rs/greybel-daemon-client: minor
rs/greybel-daemon: minor
rs/greybel-runtime-client: minor
rs/greybel-builder-client: minor
rs/greybel-toolchain: minor
duplex/daemon: patch
duplex/task: patch
duplex/world-store: patch
duplex/documents: minor
ts/greybel-daemon-client: minor
rs/greybel-cli: major
rs/greybel-mcp: minor
rs/greybel-runtime: major
rs/greybel-builder: minor
rs/greybel-runtime-stdio: minor
rs/greybel-builder-stdio: minor
rs/greyhack-world-host: major
rs/greyhack-world-server: minor
rs/greybel-documents-fs-provider: minor
rs/greybel-documents-host-provider: minor
ts/greybel-documents-host-provider: patch
rs/greybel-io-terminal: minor
rs/greybel-io-web: minor
duplex/io: patch
ts/greybel-io-web: patch
ts/greybel-vs: minor
ts/greybel-runtime-client: minor
ts/greybel-editor-web: minor
duplex/daemon-host: patch
rs/greybel-data-manager: minor
rs/greybel-daemon-web: minor
ts/greybel-daemon-web: minor
rs/greybel-runtime-web: minor
rs/greybel-builder-web: minor
rs/greyhack-world-operations-web: minor
rs/greybel-io: minor
rs/greybel-project: patch
rs/greyhack-terminal-web: patch
duplex/builder: minor
ts/greybel-builder: minor
rs/greybel-lsp-stdio: minor
rs/greybel-api-reference: none
rs/greybel-api-reference-web: none
rs/greybel-lsp-web: none
rs/greyhack-world-creation: none
rs/greyhack-world-economy: none
rs/greyhack-world-effects: none
rs/greyhack-world-guilds: none
rs/greyhack-world-intrusion: none
rs/greyhack-world-libraries: none
rs/greyhack-world-modules: none
rs/greyhack-world-npcs: none
rs/greyhack-world-operations: none
rs/greyhack-world-player: none
rs/greyhack-world-programs: none
rs/greyhack-world-router: none
rs/greyhack-world-services: none
rs/greyhack-world-shell: none
rs/greyhack-world-smart-devices: none
rs/greyhack-world-traces: none
rs/meta-utils: none
rs/miniscript-meta: none
---

- **Daemon:** `greybel-daemon` (one per machine, 127.0.0.1:41741, token file in the data folder) runs `greybel-runtime`, `greybel-builder` and one `greyhack-world-server` per seed as tasks, relays their protocol channels to the client, and stops after an idle time. New protocols: `daemon`, `task` and `daemon-host`, which never gets another major version, so clients of any version reach daemons of any version.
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
