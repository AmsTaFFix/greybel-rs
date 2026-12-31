# GreyScript emulation

`greyscript-intrinsics` implements Grey Hack's GreyScript intrinsics against a
shared, persistent world. It emulates the game's script-visible behaviour for
running and testing scripts, not every game code path.

This crate provides program-side natives, object behavior, builds and launches,
input and terminal handling, and the interpreter host.
[`greyhack-world`](../greyhack-world) assembles the generated world,
[`greyhack-world-assets`](../../../assets/rs/greyhack-world-assets) supplies its
base data and [`greyhack-behaviour`](../greyhack-behaviour) its game rules. See
[Architecture](../../../docs/architecture.md#grey-hack-components) for the
foundation, domain and server crates.

## Execution model and parity boundary

`GAME_API` registers the core API, player globals and game object methods. The
object methods are also globals under their C# names, with aliases such as
`lan_ip`, `public_ip_pc`, `scan_debuglib` and `reset_password_coin`. Calls that
reach the world go through `ServerConnection` to `WorldServer`; there is no
interpreter-local copy of the world.

`WorldServer` runs operations, ticks, saves and connection cleanup as serialized
cycles, so programs never observe a partially applied operation. Per-launch-tree
operation budgets and throttle notifications stop one busy program from
monopolizing the server.

Not emulated: the game's GUI applications, hardware-installation UI, listening
network services and general IP traffic. Service protocols exist where an
intrinsic models them; they are not socket servers. Differential tests normalize
some output and timing, so passing them proves parity only within their
coverage.

## Seeded worlds and assets

`World::generate` takes `WorldOptions`, which selects the player, numeric seed
and number of additional networks. `WorldOptions::default` uses seed 0 and five
additional networks. `World::from_seed` hashes text with FNV-1a; it and
`World::new` create only the player's network.

The world saves its SplitMix64 RNG state and uses Mono-compatible .NET
randomness where required. Identical options produce identical worlds; later
states depend on operation and tick order.

The default `PlayerOptions` is a sandbox fixture: user `test`, password `test`,
mail and bank accounts, and `metaxploit.so`, `blockchain.so` and `libssh.so` on
top of the new-game `crypto.so`. Every player computer has 2048 MB RAM and a
10,000 MB disk. Options can drop those accounts and libraries or mirror an exact
network layout.

The asset bundle supplies the game's base filesystem and command sources, not a
placeholder for every file. `include_lib` requires a file whose stored kind and
metadata identify a library; a text file named `*.so` is not enough.

## World clock, ticks, and scheduled work

The world clock is independent of the host calendar and advances only when the
host drives it:

- `world.modules.routines.advance_clock(seconds)` moves time without running
  work.
- `World::tick(seconds)` advances time and runs all routines due by then.
- `world.modules.routines.run_due_routines(budget)` runs a bounded number
  without advancing time.
- `world.modules.routines.advance_ticks(ticks, rate)` converts ticks at the
  game's 14 world seconds per real second, carrying fractions between ticks.
- `WorldServer::tick()` runs ticks due on its scheduler clock. Attaching a
  runtime starts its cooperative ticker; hosts with a manual clock call it
  themselves.

`admin.tick(seconds)` is the script-facing helper: it advances by integer seconds,
runs due routines and returns the new elapsed-second value.

The persistent routines are `ServiceRestart`, `NpcSwitch`, `CoinRound`,
`DailyUpkeep` (coin prices), `Payment` (bank subscriptions), `LibraryCheck`,
`ActiveTraceRoutine` and `PassiveTraceRoutine`. Due routines run by type
priority, due time and ID, with aging against starvation and a per-tick budget.
A late host processes a bounded catch-up window and skips older ticks.

`wait`, `poll_input`'s 250 ms suppression, Wi-Fi reconnection, camera-link
throttling and MetaMail's two-second cooldown use the interpreter's clock, not
the world clock.

## Persistence and reopening

Durable state lives in a Turso database. `World::commit` writes world metadata
and commits the active transaction; `save_into` copies the database.
`WorldServer` commits at cycle boundaries, and `admin.snapshot` saves when a
backing database exists.

`Database::open(path, schema)` is file-backed or in-memory. Web builds always
use in-memory storage, so browser state does not survive a reload unless the
host exports and restores the rows.

Opening a database creates missing tables and records one schema version per
domain in `schema_versions`; an older version runs the domain's migrations.
Opening fails when a domain is newer than supported or has no migration path.
The world host renames a world that fails to migrate or load to `.outdated` or
`.unreadable` and regenerates it; newer layouts are not modified.

Reopening removes state tied to live programs: mining, sniffer and flood
registrations, mining-round routines, script processes and script login
sessions. Protected system processes, service daemons, reverse-shell clients
and their records, NPC login sessions, service-restart and NPC-switch routines
survive. Pending mining jobs therefore do not resume after a reopen. The last
located traffic vehicle is not restored either.

## Networking, DNS, Wi-Fi, and repositories

Networks model LAN trees, gateways, addresses, ports, forwards and firewalls
without opening native sockets.

- `get_router` resolves routers and switches by public or LAN address;
  `get_switch` accepts only switches. Contacting a valid, unreserved unknown
  public address generates its network once.
- `nslookup` checks registered domains, with or without `www.`.
- Reachability checks routing, forwards, firewalls and device/network state. A
  matching firewall allow rule overrides a deny rule.
- SSH and FTP logins check accounts and run the remote encode/decode script
  where configured.
- Wi-Fi discovery uses a strict 0.5-unit range, nearest first, with
  distance-derived signal strength. Connecting has a one-second per-VM
  cooldown. Moving between routers removes stale forwards to the computer.
- `airmon`, `aireplay` and `aircrack` model monitor support, capture files,
  ACK-dependent cracking and password lookup.
- `aptclient` supports official and custom sources, updates, searches,
  installation, upgrade checks and remote repository validation.

## Files, builds, launches, processes, and services

The filesystem models users, groups, ownership, permissions, symlinks, file
kinds, sizes, timestamps and disk capacity. File content is limited to 160,000
UTF-16 code units, with further limits on node and per-folder entry counts,
name length and symlink depth (`greyhack-behaviour`,
`computer/filesystem/limits.rs`).

`shell.build` checks source and destination permissions and expands only the
entry file's `import_code` calls: absolute paths, no duplicates, at most
4,000,000 UTF-16 code units of expanded input. An imported file's own
`import_code` stays in the built source, where it is not a valid runtime global.
Compilation uses the game's strict language mode.

`launch` runs a child context in the same VM and heap. Launch trees share
terminal output and the custom object; parent values stay alive across the child
and GC. A child runtime failure resets the custom object but `launch` does not
return false. Each launch charges 25 MB of RAM, and nesting beyond 32 levels is
refused.

`start_terminal` runs the computer's `/bin/bash`, falling back to the embedded
game bash, from the user's home with a new custom object.

Closing a process ends its interpreter context. Reboots end processes and
sessions, invalidate affected objects and block the computer for three world
minutes, or 20 after a flood.

Service installation writes the configuration and executable layout and opens
the port; scheduled restarts run as routines. Repository, SSH, FTP, SMTP, HTTP,
rshell, camera, smart-appliance, ADB and SQL record state are modeled, not every
application behind those services.

## Wallets, banking, trading, and mining

- Wallets: creation, login, PINs, balances and a one-day password-reset interval.
- Coins and subwallets: settings, history, transfers and deletion.
- Banks: transfers with the game's 15% fee, histories and monthly subscriptions.
- Trading: oldest-first matching, partial fills, cancellation and daily prices.

`subwallet.mining` registers a job and waits for a host-driven coin round. A
second job for the same subwallet and computer is refused. One job wins the
supply-capped reward; `show_nodes` counts the wallet's pending jobs.

Startup checks reject damaged or corrupted GPUs. CPU deciphering without a GPU
and general hardware wear are not modeled.

## Metaxploit, sniffers, reverse shells, and crypto

`scan` and `scan_address` filter weaknesses by required Metaxploit version;
hidden zones follow the library's version relative to the world's latest.

`net_use` resolves port zero to the router kernel and other ports to the
service library behind LAN or forwarded routing. `overflow` implements local
file and router attacks with shell, computer, folder, password-change,
firewall-disable, appliance-override and traffic-override rewards. Network and
rental administrators can intercept rewards and force guest access.
Router-kernel weaknesses enforce only device count, subnet, forward and gateway
requirements; other requirement kinds pass.

`sniffer` waits for the next captured login along the device path, including
routers and hub siblings, and returns the game's credential text. `sniffer(1)`
also writes the captured encoder as `encode.src` beside the program when
permitted. It is not a general packet sniffer.

`rshell_client` reaches an installed, forwarded rshell service through the
normal checks and records a shell, up to 16 per server port. `rshell_server`
returns shells of live client processes; `rshell_remove` removes all or a given
list. Reboots and process cleanup invalidate them.

The crypto library also covers file encryption, the shared password registry,
hash deciphering, Wi-Fi cracking and SMTP user enumeration.

## NPCs, smart appliances, CCTV, and traffic

NPCs have computer accounts, mail and bank records, phones, jobs, work schedules
and sometimes licence plates. Routines log them in and out at work-block
boundaries. Administrators restore compromised generated networks when they
start work. Social-engineering logins feed sniffers and can bring an off-shift
NPC online for an hour. Phone alarms affect lateness; repeated strikes fire an
NPC. Death and firing end work logins.

Unsafe smart-appliance settings with the alarm off break the appliance for 24
world hours, reset its override, block affected CCTV and schedule death for NPCs
due to walk to it within five minutes. Changing protected settings needs the
override exploit reward.

`libtrafficnet.so` models credentials, camera-link throttling, licence-plate
decoding and vehicle lookup while a living driver commutes. An accident through
the admin helper uses the last located vehicle, consumes the police override,
kills the driver and starts a persisted 12-hour cooldown; the used override
blocks cameras after that. Vehicle movement follows schedules, not space.

## CTF and debug/zero-day libraries

CTF state is empty unless a fixture or game snapshot creates it. Intrinsics
authenticate an event, expose its content, complete a participant once with
mail, and reset passwords. Ratings refuse duplicates and self-rating and pay
rewards with .NET round-to-even. Creating and rating events are admin helpers.

Debug libraries derive challenges from their library seed and the world clock:
login and lockout, unit-test error lines, manual and automatic patches, and
zero-day payloads that return partial objects. Patch comparison ignores
whitespace and case. Zero-day addresses, requirements, rewards and names use the game's
lists, weighting and .NET random stream. Differential coverage is
fixture-based, not every generated challenge.

## `greybel:admin`: sandbox-only helpers

`#import admin from "greybel:admin"` gives Greybel's admin object, which is not
a Grey Hack library. It exports the internal global `__get_internal_greybel`,
which completion and the API reference omit; builds for Grey Hack and runs in
the game refuse the module. `GreyHackInterpreter` enables it by default;
`with_admin(false)` makes the global return `null` to approximate the game.

- `admin`: `seed`, `snapshot`, `tick`, `set_date`, `traffic_accident`,
  `networks`, `network`, `create_network`, `sudo`, `create_program`,
  `exploit_shop`, `buy_exploit`, `register_password`, `create_mail_account`,
  `create_ctf_account`, `accept_mission`, `deposit`, `grant_coins`,
  `create_ctf_event`, `rate_ctf_event`, `create_guild`,
  `release_library_version`, `report_exploit`, `debug_offer`,
  `buy_debug_offer`, `create_zero_day_chain`, `create_procedural_mission`,
  `get_mail_account`, `request_zero_day_mission`, `answer_zero_day`,
  `visit_zero_day_hack_shop`.
- `admin.network(public_ip)` returns an `adminNetwork`: `computer`,
  `add_computer`, `fire_npc`, `hire_npc`, `hire_admin`, `fire_admin`, `remove`,
  `set_net_speed`, `set_phone_alarm`, `phone_alarm`, `report_library_update`,
  `set_company_shares`, `hire_crown_shield`, `set_admin_restore`,
  `unlock_debug_library`.
- `network.computer(lan_ip)` returns an `adminComputer`: `shell`, `login`,
  `npc_login`, `add_npc`, `add_net_card`, `add_smart_appliance`,
  `set_library_version`, `set_port_library_version`, `service_records`,
  `update_service_record`, `access_cctv`, `install_smartphone_adb`.

Several helpers stand in for what the game does through its UI or server RPCs:
hiring, phone alarms, accidents, CTF creation and rating, record editing, CCTV
access and ADB installation.

## Native and WebAssembly constraints

World and protocol logic is single-threaded (`Rc`, `RefCell`, a local async
scheduler) and needs no native threads, sockets or wall clock; hosts supply
scheduling, clock, input, output and transport. On `wasm32-unknown-unknown`,
Turso uses its in-memory I/O and its wall clock stays zero, so host calendar
time cannot reach world state. Production Rust crates do not depend on the .NET
game harness.

## Real-game differential testing

[`greyhack-test-support-client`](../greyhack-test-support-client) runs parity
suites against Grey Hack and against this emulation. It mirrors the game
network, files, libraries, users, processes, hardware, NPCs, economy, date and
world secret into a Rust world, then compares output, failure state and runtime
error text. Deliberate exceptions: random ACK counts, game-selected
`normal_user` names, and a few launch and build failure texts.

For prerequisites, runner commands and the support protocol, see
[Game testing](../../../docs/game-testing.md). Host-side test helpers live in
[`greybel-test-support`](../greybel-test-support); the .NET runner and plugin
in [`greyhack-test-support`](../../dotnet/greyhack-test-support).
