---
rs/greybel-daemon-server: minor
rs/greybel-daemon-client: minor
rs/greybel-daemon: patch
rs/greybel-cli: patch
ts/greybel-daemon-client: minor
ts/greybel-vs: patch
---

- When macOS or Windows refuses to run one of Greybel's programs, `greybel`, the daemon's tasks and VS Code name the program, the cause and the fix instead of a bare start error or `SIGKILL`: Gatekeeper's download mark (System Settings › Privacy & Security or `xattr -dr com.apple.quarantine <folder>`), Microsoft Defender (Protection history and the false-positive submission portal), Smart App Control or App Control, and AppLocker policies, with `Unblock-File` advice for files that carry Windows' download mark. The original error follows in parentheses (`ProgramBlock` in Rust and TypeScript).
- On Windows, a missing program is reported with the hint that antivirus software may have removed it.
- VS Code and the TypeScript daemon client report a daemon program that can't start with its start error.
- `docs/cli.md` explains what to do when macOS or Windows blocks the programs, which aren't signed yet.
