# Changelog

## 0.2.1 · 2026-12-31

### Patch changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

## 0.2.0 · 2026-12-18

### Minor changes

- JSON formats shared between programs use typedef schemas with generated Rust, TypeScript and C# types: `greybel game --json` (`schemas/greyhack-setup`), the editor service (`schemas/editor-service`), the release feed (`schemas/greybel-release`), message-hook payloads and source maps (`schemas/message-hook`, `schemas/source-map`, `schemas/greybel-build`), `worlds.json` (`schemas/world-index`), `greybel world list --json` (`schemas/world-list`), `toolchains.json` (`schemas/toolchain-index`), `update-check.json` (`schemas/update-check`) and greybel-vs's settings (`schemas/greybel-vs`).

  - Builds write `.greybel-source-maps.json` into the output folder (CLI, MCP, VS Code); the MCP `source_position` tool maps a built line back to its source.
  - Default ports and idle timeouts are protocol constants: `DEFAULT_PORT` of greyhack 2.0 (7777) and of daemon (41741), `DEFAULT_IDLE_TIMEOUT_SECONDS` of daemon and world 1.1. greyhack-message-hook-client's `Client` is in the default feature `client`.
  - The editor service responds to an invalid body with `400` and the path, line and column of the first wrong value (was `422`); its Docker image builds from the repository root.
  - **Upgrade (`greybel game --json`):** each line is an object named after its event (`{"progress":{"message":"text"}}`) instead of a `type` field; `readiness` is an object named after its state (`{"Ready":{"port":7777}}`) instead of `kind`; BepInEx majors are `"Stable"` and `"Beta"`.
  - **Upgrade (Rust):** greyhack-message-hook-client's `ContextBreakpoint` is `Breakpoint`, variables are a `BTreeMap<String, String>`, and payloads use typecast-json instead of serde. greybel-source-map's `serde` feature is removed (use `LineMap`, feature `json`).

### Patch changes

- - Each editor starts programs from its own release range. An `io` compatibility change starts a new range, so editors never start programs with an incompatible `io` major.

## 0.1.0 · 2026-11-18

- First version: shared workspaces in Postgres, the legacy `/code` API, save limit per client IP, CORS and request logs.
