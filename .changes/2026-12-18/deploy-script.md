---
duplex/greyhack: major
duplex/builder: minor
duplex/runtime: minor
dotnet/GreyHackMessageHook: major
dotnet/GreyHackMessageHookProxy: major
rs/greybel-deploy: minor
rs/greybel-bundler: major
rs/greybel-builder: minor
rs/greybel-runtime: minor
rs/greybel-project: minor
rs/greyhack-message-hook-client: major
rs/greyscript-intrinsics: minor
rs/greybel-library: minor
rs/greybel-cli: minor
rs/greybel-mcp: minor
ts/greybel-builder: minor
ts/greybel-runtime: minor
ts/greybel-vs: minor
schema/deploy: patch
---

- Builds, imports and in-game asset sync run through one GreyScript deploy script (new crate `greybel-deploy`, schema `schemas/deploy`) that the message hook uploads, compiles through the code editor before opening the terminal, then runs as the player. The script requests batches of commands (`Check`, `Write`, `Compile`, `Cleanup`, `Finish`, `Plan`) through hidden `user_input` prompts and reports each step to Greybel; command lines over 2 MiB of UTF-8 go in parts, and each file is one `set_content`. Because it runs as the player, builds, imports and asset sync work the same in multiplayer.
- The deploy script prints a structured `Progress` line for each step, which the hook relays to Greybel and removes from the build terminal, followed by a plain sentence for a player watching it. The CLI, VS Code and MCP report each step as it happens (builder 2.0 `DeployProgress` with the new stages `Check`, `Deletion`, `Write`, `CompilationStart`, `CompilationEnd`, `Failure` and `Completion`, and `DeployReport` with `write_count`, `match_count`, `delete_count` and `compile_count`; `BuildResult.deploy` has the counts).
- The deploy script's code is the same for every deploy: it reads the session's temporary folder and the project's asset record from its program arguments, `--temporary-folder=<folder>` and `--record=<name>`, which `DeploySessionRpc.arguments` carries and the hook types after the program's path (the simulator passes them as `params`); an unknown or empty argument ends the script with a `Failure` progress line.
- Greybel, the deploy script and the message hook read deploy lines at the schema minor in their header and ignore or refuse a newer one.
- The hook moves `/bin/bash` back after opening the deploy terminal whatever the outcome, including a failure, a stall of the game or a stop, and closes the deploy's windows only after that.
- The simulator runs the same deploy script against its world with the same commands, so simulated and in-game launches report assets alike: `Assets: 3 written, 22 unchanged, 1 deleted.`
- Each project has its own asset record in the asset folder, `.greybel-assets-<key>` with a key derived from the project folder, which lists the MD5 of each asset as Grey Hack's `md5` computes it; an asset whose copy in the game differs is written again, and a deploy deletes only assets that its own project's record lists, so projects can share an asset folder.
- The project key depends only on the project folder, however it is spelled, whichever entry, profile or variables a build or run uses and whether the CLI, VS Code or the MCP starts it; a copy of the project in another folder, such as a git worktree, has its own key and record.
- A build into a folder that earlier builds wrote (the MCP's `output`, the CLI's `--disable-build-folder`) deletes the installer scripts and `build.assets.bundle` parts of earlier builds that it no longer writes, `installer<N>.src` only when it starts with Greybel's installer header and `.greybel-bundle-<key>.<n>` only with the build's own key, and says how many it removed.
- **Upgrade:** greyhack protocol 2.0 replaces `CreateBuildRpc`, `AddResourceToBuildRpc`, `AddScriptToBuildRpc`, `PerformBuildRpc`, `BuildStateServerRpc`, `DisposeBuildRpc` and their responses with `DeploySessionRpc`, `DeployInputRpc`, `DisposeDeploySessionRpc`, `DeployPromptRpc`, `DeployProgressRpc` and `DeployCompletionRpc`. The hook client's `Build`, `create_build`, `write_files`, `read_file` and `delete_file` give way to `Client::start_deployment` and `Deployment::run`. `greybel-bundler` no longer exports `Deployment`. greyscript-intrinsics exports `SingleSourceProvider`.
