# GreyHackBrowser

## 0.2.1 · 2026-12-31

### Dependencies

- Update `greyhack-browser-bridge` 0.2.0 to 0.2.1 with the following changes:
  - **Update the message hook too: run `greybel doctor --fix`.**

## 0.2.0 · 2026-12-18

### Minor changes

- - **Browser plugin:** the new BepInEx plugin `greyhack-browser` renders Grey Hack's browser pages with Ultralight 2.0 on Windows, Linux and macOS. It supports page input, images and the clipboard, and the game's renderer remains when Ultralight can't start.
  - **Bridge and renderer:** the Rust library `greyhack-browser-bridge` starts a separate renderer process, `greyhack-browser-renderer`, and exchanges frames and events with it over the `greyhack-browser` protocol. It stops unresponsive renderers and starts a new one after an unexpected exit.
  - **Sandbox:** the renderer is sandboxed on macOS, Linux and Windows, without network access or child processes. It can read the plugin folder and required system files, and write only Ultralight's cache.
  - **Untrusted pages:** buttons work only on company pages and only for real presses by the player. A page reaches the clipboard only during the player's copy and paste, and `eval`, `new Function`, WebAssembly and fonts and media from `data:` addresses are disabled.
  - **Network requests:** pages can't reach the network: the free Ultralight edition ignores network-request callbacks, so a Content-Security-Policy that allows only local content, navigation checks and a file system that serves only Ultralight's resources and the game's images block it, and new windows and downloads are refused.

### Patch changes

- greyhack-browser-bridge: - The builder, runtime and doctor programs and the browser's renderer end with exit code 101 when they fail with an internal error. The daemon and the browser plugin report the end like any other.
  - Text these programs print to standard output appears in their log and doesn't break their connection.
  - When the daemon stops, the programs its tasks started stop with it.
