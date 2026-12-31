---
ts/greybel-vs: major
rs/greybel-builder: minor
ts/greybel-builder: minor
duplex/builder: minor
rs/greyhack-setup: minor
rs/greyhack-setup-wizard: minor
dotnet/GreyHackMessageHook: major
rs/greybel-project: minor
rs/greybel-mcp: patch
rs/greybel-cli: minor
ts/greybel-api-reference-site: patch
rs/greybel-runtime: patch
ts/greybel-lsp-web: patch
rs/greyhack-world-operations-web: patch
---

- **Overview:** the new Overview view in the Greybel sidebar has the panes Project (the entry, profile and `greybel.json` of the active file's project, with Run, Debug, Build and the other actions; with several entries, a select of the entry that runs and a checkbox for each entry Build builds), Jobs (builds, imports, runs and debug sessions, with cancellation), Profiler (once a profiled run exists), Grey Hack (whose **Set Up or Update Grey Hack...** opens the setup page in an editor tab), Simulator and Health (Greybel's checks, each with a tooltip that explains what it verifies). Simulator and Health start collapsed, and Health expands when a check reports a problem. Native programs also list and delete saved worlds. **Settings** in the Project pane opens Greybel's settings.
- **Commands:** **Build root file**, **Run root file** and **Debug root file** are **Build entries**, **Run entry** and **Debug entry**; **API documentation** is **API reference**, **Import file into the game** is **Import into Grey Hack**, and **Reset the mock world** is **Reset the simulated world**.
- **Run history and profiling:** expandable job details, run/debug/build again actions, per-run daemon titles, a sortable profile pane with source links, and optional CodeLens for self time and calls. Launch configurations accept `profile: true`. **Open output** selects a run's source, restoring its read-only final screen after eviction or reload. A run's details count its frames: the simulator's output batches or the game frames in which Grey Hack drew output.
- **Output preview:** the terminal in a window like Grey Hack's Terminal, titled after its source, with the output of the last runs. Jobs retain up to 2,000 entries after the last clear.
- **Builds:** a build or import started while one runs cancels the running one; the latest 20 per workspace are listed.
- **Native programs:** one universal VSIX without native programs replaces the nine platform packages. The extension prompts once to install the native toolchain of its version (**Greybel: Install Greybel's programs**); until then, and where native programs can't run (VSCodroid), the WebAssembly programs run, with an unsaved world and without Grey Hack. Without a running daemon, it installs them by running its release's `greybel-daemon` once as an installer, then starts the installed version's daemon.
- Builds and debug sessions are tasks of the machine's daemon; `greybel.world.port` is replaced by `greybel.daemon.port`.
- **Create greybel.json** and `greybel init` write the entry and the default seed.
- `greybel.features` (default `["terminal-extension"]`) selects the Greybel features a simulated run enables; launch configurations accept `features`, and `greybel.json` `run.features` is the default. An empty list runs with a vanilla Grey Hack terminal, for testing a program's fallback.
- `poll_input` reads an arrow or function key correctly when the terminal hands over several keys at once, such as an arrow key's automatic repeats.
- A GreyScript launch configuration starts a debug session even when no GreyScript file has been opened yet: the extension activates on `onDebugResolve:greyscript` as well as on the language.
- **Entries:** with several entries in `greybel.json`, **Greybel: Select entry** selects the entry that Run, Debug and Import use, and **Greybel: Select entries to build** those that **Build entries** builds in one build, by default all of them. The choices are stored per project in the workspace, and the status bar shows the entry beside the profile.
- With `greybel.transpiler.watch` on, a change while `greybel.json` is invalid skips the build and shows a warning with the error and its line and column, once per error.
- While `greybel.json` is invalid, Run, Debug, launch configurations, Build, Import, Share, transforms and the entry and profile selection start nothing and show a warning whose **Go to error** opens `greybel.json` at the error. The settings synchronization shows the same warning once per error, also for valid JSON that isn't an object.
- The descriptions of `greybel.transpiler.obfuscation`, `build.obfuscation` in `greybel.json` and the `obfuscation` of the MCP `transform` tool say what it does: shortened names may use non-ASCII characters.
