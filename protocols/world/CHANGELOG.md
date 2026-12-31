# world

## 2.0 · 2026-12-31

### Major changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

## 1.1 · 2026-12-18

### Minor changes

- # Grey Hack 0.9.7449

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
- JSON formats shared between programs use typedef schemas with generated Rust, TypeScript and C# types: `greybel game --json` (`schemas/greyhack-setup`), the editor service (`schemas/editor-service`), the release feed (`schemas/greybel-release`), message-hook payloads and source maps (`schemas/message-hook`, `schemas/source-map`, `schemas/greybel-build`), `worlds.json` (`schemas/world-index`), `greybel world list --json` (`schemas/world-list`), `toolchains.json` (`schemas/toolchain-index`), `update-check.json` (`schemas/update-check`) and greybel-vs's settings (`schemas/greybel-vs`).

  - Builds write `.greybel-source-maps.json` into the output folder (CLI, MCP, VS Code); the MCP `source_position` tool maps a built line back to its source.
  - Default ports and idle timeouts are protocol constants: `DEFAULT_PORT` of greyhack 2.0 (7777) and of daemon (41741), `DEFAULT_IDLE_TIMEOUT_SECONDS` of daemon and world 1.1. greyhack-message-hook-client's `Client` is in the default feature `client`.
  - The editor service responds to an invalid body with `400` and the path, line and column of the first wrong value (was `422`); its Docker image builds from the repository root.
  - **Upgrade (`greybel game --json`):** each line is an object named after its event (`{"progress":{"message":"text"}}`) instead of a `type` field; `readiness` is an object named after its state (`{"Ready":{"port":7777}}`) instead of `kind`; BepInEx majors are `"Stable"` and `"Beta"`.
  - **Upgrade (Rust):** greyhack-message-hook-client's `ContextBreakpoint` is `Breakpoint`, variables are a `BTreeMap<String, String>`, and payloads use typecast-json instead of serde. greybel-source-map's `serde` feature is removed (use `LineMap`, feature `json`).
