---
schema/greybel: patch
duplex/runtime: minor
rs/greybel-io: minor
rs/greybel-io-web: minor
rs/greybel-io-terminal: minor
rs/greybel-runtime: minor
rs/greybel-project: minor
rs/greybel-cli: minor
rs/greybel-terminal-extension: minor
rs/greyhack-message-hook-client: minor
rs/greybel-library: minor
rs/greybel-mcp: patch
schema/terminal-extension: patch
duplex/greyhack: patch
dotnet/GreyHackMessageHook: minor
dotnet/GreyHackMessageHookProxy: minor
ts/greybel-project: minor
ts/greybel-runtime: minor
ts/greybel-vs: minor
ts/greybel-api-reference-web: patch
---

- `run.keyReleaseDelay` in `greybel.json` and the VS Code setting `greybel.interpreter.keyReleaseDelay` set how many milliseconds a key without a repeat counts as down after its last character, for runs from VS Code's terminal and the CLI's terminal, which send no key-up events. The default is 300 ms. A value below the keyboard's repeat delay releases a key that stays down until its first repeat arrives.
- A program sees a tap from those terminals down for the key release delay from when Greybel receives it, even when the next snapshot `poll_input` delivers comes up to 0.25 s later: snapshots carry the release time of each key that hasn't repeated (`releases` of the terminal extension's `InputSection`), and `greybel.active_keys` and `greybel.is_key_active` omit a key past it. A key that repeated stays down until a later snapshot. In Grey Hack, the runtime sends the release delays with `TerminalKeysRpc`'s `release_delays`, a map from key name to milliseconds, and the message hook records the release times.
- `greybel execute` and `greybel repl` take `--key-release-delay MILLISECONDS`, which overrides `run.keyReleaseDelay`.
- The runtime protocol's `Launch` takes `key_release_delay`, the delay for a page that reports no active keys.
