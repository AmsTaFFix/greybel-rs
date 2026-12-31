---
rs/greybel-editor-service: minor
ts/greybel-editor-service-client: minor
ts/greybel-editor-web: patch
ts/greybel-vs: minor
rs/greybel-toolchain: minor
rs/greybel-cli: patch
rs/greyhack-setup: major
rs/greybel-mcp: patch
rs/greyhack-setup-wizard: patch
dotnet/GreyHackTestSupport: minor
rs/greyhack-message-hook-client: major
rs/greybel-source-map: major
rs/greybel-builder: minor
rs/greybel-runtime: patch
ts/greybel-builder: minor
dotnet/GreyHackMessageHook: major
rs/greyhack-world-missions: none
ts/greybel-builder-web: patch
rs/greyhack-world-host: patch
rs/greyhack-world-core: patch
rs/greyhack-world: patch
duplex/greyhack: minor
duplex/daemon: patch
duplex/world: minor
rs/greybel-daemon-server: patch
rs/greybel-runtime-client: patch
rs/greybel-lsp: patch
ts/greybel-daemon-client: minor
ts/greybel-project: minor
schema/editor-service: patch
schema/greybel-build: patch
schema/greybel-release: patch
schema/greybel-vs: patch
schema/greyhack-setup: patch
schema/message-hook: patch
schema/source-map: patch
schema/toolchain-index: patch
schema/update-check: patch
schema/world-index: patch
schema/world-list: patch
---

JSON formats shared between programs use typedef schemas with generated Rust, TypeScript and C# types: `greybel game --json` (`schemas/greyhack-setup`), the editor service (`schemas/editor-service`), the release feed (`schemas/greybel-release`), message-hook payloads and source maps (`schemas/message-hook`, `schemas/source-map`, `schemas/greybel-build`), `worlds.json` (`schemas/world-index`), `greybel world list --json` (`schemas/world-list`), `toolchains.json` (`schemas/toolchain-index`), `update-check.json` (`schemas/update-check`) and greybel-vs's settings (`schemas/greybel-vs`).

- Builds write `.greybel-source-maps.json` into the output folder (CLI, MCP, VS Code); the MCP `source_position` tool maps a built line back to its source.
- Default ports and idle timeouts are protocol constants: `DEFAULT_PORT` of greyhack 2.0 (7777) and of daemon (41741), `DEFAULT_IDLE_TIMEOUT_SECONDS` of daemon and world 1.1. greyhack-message-hook-client's `Client` is in the default feature `client`.
- The editor service responds to an invalid body with `400` and the path, line and column of the first wrong value (was `422`); its Docker image builds from the repository root.
- **Upgrade (`greybel game --json`):** each line is an object named after its event (`{"progress":{"message":"text"}}`) instead of a `type` field; `readiness` is an object named after its state (`{"Ready":{"port":7777}}`) instead of `kind`; BepInEx majors are `"Stable"` and `"Beta"`.
- **Upgrade (Rust):** greyhack-message-hook-client's `ContextBreakpoint` is `Breakpoint`, variables are a `BTreeMap<String, String>`, and payloads use typecast-json instead of serde. greybel-source-map's `serde` feature is removed (use `LineMap`, feature `json`).
