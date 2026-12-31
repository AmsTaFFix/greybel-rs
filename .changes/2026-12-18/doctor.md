---
rs/greybel-doctor: minor
rs/greybel-doctor-stdio: minor
schema/doctor: patch
duplex/doctor: patch
schema/greyhack-setup: patch
rs/greyhack-setup: minor
rs/greybel-toolchain: minor
rs/greybel-cli: major
rs/greybel-mcp: major
rs/greyhack-setup-wizard: minor
ts/greybel-vs: minor
rs/greybel-daemon-server: minor
rs/greybel-daemon-client: patch
rs/greybel-data-manager: minor
rs/greyhack-message-hook-client: minor
ts/greybel-api-reference-web: patch
---

- **Doctor:** `greybel doctor` checks programs the system can block, a newer release, this version's programs in the toolchain store, the daemon and its version, BepInEx, the message hook and its version, the duplicate `libsteam_api.dylib` on macOS, the `terminal-extension` feature, the Steam launch option and whether the hook responds. The checks only read; a blocked program's check names the command that removes the download mark. The hook connection check names the port it connects to and where the port comes from; when another tool chose it, such as the MCP server's `--port`, and the inspected folder's game isn't running or its hook listens on another port, the check warns that the game that responds is another installation and points to `--game`.
- `greybel doctor --fix` applies the report's fixes after one confirmation (`--yes` skips it), `--fix ID` one of them, and `--json` prints the report of `schemas/doctor`. The fix `update-greybel` installs the new version in the toolchain store and replaces `greybel`, then runs the new `greybel doctor --fix` for the other fixes; `install-toolchain` installs this version's programs there, also again when one is missing.
- **CLI:** `greybel update` is removed: the doctor reports a newer release, and its fixes update greybel and install its programs in the toolchain store. `greybel setup` is `greybel game`. The help lists the development commands first, then `doctor`, `game` and `daemon`.
- For a development build, the doctor reports `dev/<branch>` without release, update or download fixes, and names `make install-toolchain` when it is missing.
- **Setup wizard:** a Greybel card shows the doctor's checks of the toolchain store and the daemon, and its fixes join the review before **Apply**. The message hook card has a switch for the terminal extension.
- **Doctor program:** `greybel-doctor`, a new program of the release and the toolchain, serves the new `doctor` protocol as a task of the daemon: the doctor's checks and fixes and the setup page's changes to Grey Hack, for editors without the `greybel` CLI. It doesn't report `update-greybel` for an editor's programs, which are updated with the editor.
- **VS Code:** the Overview's Health pane shows the doctor's checks and applies a fix with its **Fix** button, and the **Set up Grey Hack** page reads and changes the game, both through the daemon's `greybel-doctor`; the extension never starts the `greybel` CLI. It starts only `greybel-daemon`, whose start error names a program the system blocks. VS Code offers to replace an older daemon through the daemon-host protocol; when tasks are running, the Health fix and the version warning's **Update the daemon** button name them and prompt for confirmation before stopping them to update, as `greybel doctor` does.
- The schemas `doctor` and `greyhack-setup` have binary codecs in Rust and greybel-vs's TypeScript, for the `doctor` protocol. `greyhack-setup` declares `HookReleaseTag`, which selects the message hook release for the protocol's `InstallHook`: the newest release or a release identified by its tag.
- **MCP:** `doctor` returns the report, `doctor_fix` applies one of its fixes, and `game` changes the setup, also its features with `set_features`. The skills describe how to set up Greybel and the message hook with them.
- `ProgramBlock::unblock_command` names the command that removes the download mark, and `HookConnection::probe` connects to the message hook once with a short timeout.
- The `daemon` check reports a daemon that has its run lock but doesn't accept connections on the port or doesn't respond within 10 s, with its process id; the fix `stop-daemon` kills that process only while it has the run lock.
- The `data-folder` check writes and removes a probe file in the data folder and the folders of toolchains, daemon files and worlds, names `GREYBEL_TOOLCHAINS`, `GREYBEL_DAEMON_FOLDER` and `GREYBEL_WORLDS` when they set one, checks the worlds folder of `greybel mcp --worlds` in the MCP `doctor`, checks a missing folder through its nearest existing ancestor without creating it, names the step that makes a folder writable, and warns when a volume has less than about 1 GB free.
