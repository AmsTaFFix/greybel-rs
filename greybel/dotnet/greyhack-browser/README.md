# greyhack-browser

BepInEx plugin that renders the pages of Grey Hack's in-game browser (banks, shops, jobs, ISPs and the pages of
players' web servers) with [Ultralight](https://ultralig.ht) instead of the game's PowerUI. The native side is
[`greyhack-browser-bridge`](../../rs/greyhack-browser-bridge/README.md): Ultralight runs in a separate, sandboxed
renderer process without network access, and every network request of a page is blocked. The plugin is not part of
the current release.

Before Ultralight shows a page, HTML 4 markup (`<font>`, `<center>`, CSS written as attributes) is rewritten, known
broken game pages are replaced by repaired versions, PowerUI's default style sheet and zoom are added, and image
references point at the game's images.

## Buttons and the clipboard

Pages are written by other players and run JavaScript, so the plugin trusts nothing a page sends:

- **Buttons:** as in the game, pages the game loads with button listeners have working buttons. `ButtonPressGate`
  accepts a reported press of a `.btn.btn-primary` element only if its id is one of the page's buttons in the loaded
  HTML, during a real left mouse press, within half a second of it, and once per press.
- **Copying:** a Copy or Cut shortcut supplies a one-time operation identifier. `ClipboardWriteGate` accepts one
  matching clipboard write for that view within half a second. Clicks, other keys and scripts outside input cannot
  write the system clipboard.
- **Pasting:** a page reads the system clipboard only during the paste shortcut.

## Prerequisites

- .NET 10 SDK, and Grey Hack's assemblies from `GREY_HACK_PATH` (game folder) or `GREY_HACK_MANAGED_PATH` (its
  `Managed` folder).
- The Rust toolchain for the bridge, and for running it an Ultralight 2.0 SDK:
  `.github/scripts/download-ultralight.sh <windows-x64|linux-x64|macos-x64|macos-arm64> <folder>` extracts the pinned
  free SDK.

## Build and install

From `greybel/dotnet`:

```sh
make browser          # Release builds for BepInEx 5 and 6
make browser-debug
```

| Configuration | Assembly below `src/bin/` |
|---|---|
| `Release-BepInEx5`, `Debug-BepInEx5` | `<configuration>/BepInEx5/netstandard2.1/GreyHackBrowser5.dll` |
| `Release-BepInEx6`, `Debug-BepInEx6` | `<configuration>/BepInEx6/netstandard2.1/GreyHackBrowser.dll` |

The packaging layout has one archive per platform and BepInEx major, to extract into the game folder:

```
BepInEx/plugins/GreyHackBrowser/
  GreyHackBrowser5.dll or GreyHackBrowser.dll
  HtmlAgilityPack.dll
  greyhack_browser_bridge.dll, libgreyhack_browser_bridge.so or .dylib
  greyhack-browser-renderer(.exe)   the sandboxed renderer process
  Ultralight's libraries: UltralightCore, WebCore, Ultralight, AppCore
  resources/       icudt67l.dat, cacert.pem
  LICENSE          the plugin's licence
  ultralight-licenses/  Ultralight's licence, EULA and third-party notices
```

On macOS the libraries and renderer are universal (Apple silicon and Intel) but not notarized: after extracting a
downloaded archive, run `xattr -dr com.apple.quarantine BepInEx/plugins/GreyHackBrowser` in the game folder so the game
can load them. The BepInEx setting `General.Enabled` switches back to PowerUI. If Ultralight can't start, the plugin
logs why and the game uses PowerUI.

## Tests

```sh
ULTRALIGHT_SDK=/tmp/ultralight dotnet test --solution GreyHackBrowser.slnx
```

The tests call the bridge and its renderer through the plugin's generated `NativeMethods.g.cs`, and are skipped
without `ULTRALIGHT_SDK`; the gate tests need no SDK. `dotnet test --project game-tests` applies the plugin's Harmony
patches to the installed game's assemblies.

## Ultralight's licence

The plugin uses the free edition of Ultralight under the Ultralight Free License Agreement, which among other things
forbids modifying Ultralight or linking it statically. The agreement, its end-user licence agreement and Ultralight's
third-party notices are in each archive's `ultralight-licenses/` folder. Ultralight (c) Ultralight, Inc.
