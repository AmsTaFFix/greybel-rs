---
rs/greyhack-world: patch
rs/greyhack-world-assets: patch
rs/greyhack-world-core: patch
rs/greyhack-world-creation: patch
rs/greyhack-world-guilds: patch
rs/greyhack-world-libraries: patch
rs/greyhack-world-npcs: patch
rs/greyhack-world-services: patch
rs/greyhack-world-shell: patch
rs/greyscript-intrinsics: patch
rs/greyhack-behaviour: patch
rs/greyscript-meta: patch
duplex/greyhack: minor
duplex/world: minor
ts/greyhack-world-operations: patch
rs/greyhack-message-hook-client: minor
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: minor
dotnet/GreyHackTestSupport: none
---
# Grey Hack 0.9.7449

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
