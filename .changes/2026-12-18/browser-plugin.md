---
dotnet/GreyHackBrowser: minor
duplex/browser: patch
rs/greyhack-browser-bridge: minor
---

- **Browser plugin:** the new BepInEx plugin `greyhack-browser` renders Grey Hack's browser pages with Ultralight 2.0 on Windows, Linux and macOS. It supports page input, images and the clipboard, and the game's renderer remains when Ultralight can't start.
- **Bridge and renderer:** the Rust library `greyhack-browser-bridge` starts a separate renderer process, `greyhack-browser-renderer`, and exchanges frames and events with it over the `greyhack-browser` protocol. It stops unresponsive renderers and starts a new one after an unexpected exit.
- **Sandbox:** the renderer is sandboxed on macOS, Linux and Windows, without network access or child processes. It can read the plugin folder and required system files, and write only Ultralight's cache.
- **Untrusted pages:** buttons work only on company pages and only for real presses by the player. A page reaches the clipboard only during the player's copy and paste, and `eval`, `new Function`, WebAssembly and fonts and media from `data:` addresses are disabled.
- **Network requests:** pages can't reach the network: the free Ultralight edition ignores network-request callbacks, so a Content-Security-Policy that allows only local content, navigation checks and a file system that serves only Ultralight's resources and the game's images block it, and new windows and downloads are refused.
