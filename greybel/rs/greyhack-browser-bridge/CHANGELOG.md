# greyhack-browser-bridge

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

- - **Browser plugin:** the new BepInEx plugin `greyhack-browser` renders Grey Hack's browser pages with Ultralight 2.0 on Windows, Linux and macOS. It supports page input, images and the clipboard, and the game's renderer remains when Ultralight can't start.
  - **Bridge and renderer:** the Rust library `greyhack-browser-bridge` starts a separate renderer process, `greyhack-browser-renderer`, and exchanges frames and events with it over the `greyhack-browser` protocol. It stops unresponsive renderers and starts a new one after an unexpected exit.
  - **Sandbox:** the renderer is sandboxed on macOS, Linux and Windows, without network access or child processes. It can read the plugin folder and required system files, and write only Ultralight's cache.
  - **Untrusted pages:** buttons work only on company pages and only for real presses by the player. A page reaches the clipboard only during the player's copy and paste, and `eval`, `new Function`, WebAssembly and fonts and media from `data:` addresses are disabled.
  - **Network requests:** pages can't reach the network: the free Ultralight edition ignores network-request callbacks, so a Content-Security-Policy that allows only local content, navigation checks and a file system that serves only Ultralight's resources and the game's images block it, and new windows and downloads are refused.

### Patch changes

- - The builder, runtime and doctor programs and the browser's renderer end with exit code 101 when they fail with an internal error. The daemon and the browser plugin report the end like any other.
  - Text these programs print to standard output appears in their log and doesn't break their connection.
  - When the daemon stops, the programs its tasks started stop with it.
